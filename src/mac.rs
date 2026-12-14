use std::io::{self, Read};
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;

use crate::inventory::{self, Inventory};
use crate::report::{DoctorRow, Status, Updates};

const OUTPUT_GRACE: Duration = Duration::from_secs(1);
/// How long a stopped command's process group has to exit on SIGTERM before
/// it is killed.
const KILL_GRACE: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subcommand {
    Status,
    Doctor,
    Updates,
    Inventory,
}

impl Subcommand {
    pub fn name(self) -> &'static str {
        match self {
            Subcommand::Status => "status",
            Subcommand::Doctor => "doctor",
            Subcommand::Updates => "updates",
            Subcommand::Inventory => "inventory",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Failure {
    pub subcommand: Subcommand,
    pub reason: String,
}

pub type Reading<T> = Result<T, Failure>;

#[derive(Clone, Debug)]
pub struct Mac {
    pub program: PathBuf,
    pub checkout: PathBuf,
    pub timeout: Duration,
}

impl Mac {
    pub fn status(&self) -> Reading<Status> {
        self.read(Subcommand::Status)
    }

    pub fn doctor(&self) -> Reading<Vec<DoctorRow>> {
        self.read(Subcommand::Doctor)
    }

    pub fn updates(&self) -> Reading<Updates> {
        self.read(Subcommand::Updates)
    }

    pub fn inventory(&self) -> Reading<Inventory> {
        let inventory: Inventory = self.read(Subcommand::Inventory)?;
        if inventory.version != inventory::VERSION {
            return Err(Failure {
                subcommand: Subcommand::Inventory,
                reason: format!(
                    "inventory version {}, macbar reads {}",
                    inventory.version,
                    inventory::VERSION
                ),
            });
        }
        Ok(inventory)
    }

    fn read<T: DeserializeOwned>(&self, subcommand: Subcommand) -> Reading<T> {
        let fail = |reason: String| Failure { subcommand, reason };
        if !self.checkout.is_dir() {
            return Err(fail(format!("{} is missing", self.checkout.display())));
        }
        let mut child = Command::new(&self.program)
            .args([subcommand.name(), "--json"])
            .current_dir(&self.checkout)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .process_group(0)
            .spawn()
            .map_err(|err| fail(format!("{} did not start: {err}", self.program.display())))?;
        let stdout = drain(child.stdout.take());
        let stderr = drain(child.stderr.take());
        let deadline = Instant::now() + self.timeout;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(100)),
                Ok(None) => {
                    abandon(child, false, [stdout, stderr]);
                    return Err(fail(format!(
                        "no answer after {} s",
                        self.timeout.as_secs()
                    )));
                }
                // A non-blocking waitpid fails only with ECHILD: something else
                // reaped the child, so its pid may already name another process
                // and is not signalled. https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man2/waitpid.2.html
                Err(err) => return Err(fail(format!("could not wait for it: {err}"))),
            }
        };
        let closing = Instant::now() + OUTPUT_GRACE;
        while !(stdout.is_finished() && stderr.is_finished()) {
            if Instant::now() >= closing {
                // The pid of a reaped leader is not reused while its process
                // group has members, so this reaches only what the command left
                // running. https://pubs.opengroup.org/onlinepubs/9799919799/basedefs/V1_chap04.html
                abandon(child, true, [stdout, stderr]);
                return Err(fail(format!(
                    "output still open {} s after it exited",
                    OUTPUT_GRACE.as_secs()
                )));
            }
            thread::sleep(Duration::from_millis(100));
        }
        let output = |reader: thread::JoinHandle<io::Result<Vec<u8>>>| match reader.join() {
            Ok(Ok(bytes)) => Ok(bytes),
            Ok(Err(err)) => Err(fail(format!("reading its output failed: {err}"))),
            Err(_) => Err(fail("reading its output panicked".to_owned())),
        };
        let stdout = output(stdout)?;
        let stderr = output(stderr)?;
        interpret(subcommand, status.code(), &stdout, &stderr)
    }
}

/// Exit 0 and 1 carry a document and anything else is an error, as
/// https://github.com/ranokay/dotfiles/blob/main/docs/json.md defines.
pub fn interpret<T: DeserializeOwned>(
    subcommand: Subcommand,
    code: Option<i32>,
    stdout: &[u8],
    stderr: &[u8],
) -> Reading<T> {
    let fail = |reason: String| Failure { subcommand, reason };
    match code {
        Some(0 | 1) => {
            serde_json::from_slice(stdout).map_err(|err| fail(format!("unreadable output: {err}")))
        }
        Some(code) => {
            let stderr = String::from_utf8_lossy(stderr);
            let first = stderr.lines().map(str::trim).find(|line| !line.is_empty());
            Err(fail(match first {
                Some(line) => format!("exit {code}: {line}"),
                None => format!("exit {code}"),
            }))
        }
        None => Err(fail("ended by a signal".to_owned())),
    }
}

fn drain(pipe: Option<impl Read + Send + 'static>) -> Reader {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    })
}

type Reader = thread::JoinHandle<io::Result<Vec<u8>>>;

/// Stops the command's process group with SIGTERM, then with SIGKILL if
/// anything of it is left after `KILL_GRACE`, and reaps the leader.
///
/// While the leader is unreaped its pid, and so the group's id, cannot be
/// reused, so the group is killed whether or not it already exited. Once the
/// leader is `reaped`, the group is killed only while a reader is still
/// waiting: something in the group still holds the output open, so the group
/// still exists.
fn abandon(mut child: Child, reaped: bool, readers: [Reader; 2]) {
    let leader = child.id();
    signal_group(leader, "TERM");
    thread::spawn(move || {
        thread::sleep(KILL_GRACE);
        if !reaped || readers.iter().any(|reader| !reader.is_finished()) {
            signal_group(leader, "KILL");
        }
        if let Err(err) = child.wait() {
            eprintln!("macbar: waiting for a stopped mac command failed: {err}");
        }
    });
}

/// Sends `signal` to the process group `leader` leads. A group that already
/// exited is not an error: a SIGKILL that finds nothing to kill is the
/// expected end.
fn signal_group(leader: u32, signal: &str) {
    let result = Command::new("/bin/kill")
        .args([&format!("-{signal}"), "--", &format!("-{leader}")])
        .stderr(Stdio::null())
        .status();
    match result {
        Ok(status) if status.success() || signal == "KILL" => {}
        Ok(status) => eprintln!("macbar: SIG{signal} to process group {leader} failed: {status}"),
        Err(err) => eprintln!("macbar: SIG{signal} to process group {leader} failed: {err}"),
    }
}
