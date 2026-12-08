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
                    abandon(child);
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
                abandon(child);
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

fn drain(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<io::Result<Vec<u8>>> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            pipe.read_to_end(&mut bytes)?;
        }
        Ok(bytes)
    })
}

fn abandon(mut child: Child) {
    stop_group(child.id());
    thread::spawn(move || {
        if let Err(err) = child.wait() {
            eprintln!("macbar: waiting for a stopped mac command failed: {err}");
        }
    });
}

fn stop_group(leader: u32) {
    let result = Command::new("/bin/kill")
        .args(["-TERM", "--", &format!("-{leader}")])
        .status();
    match result {
        Ok(status) if status.success() => {}
        Ok(status) => eprintln!("macbar: stopping process group {leader} failed: {status}"),
        Err(err) => eprintln!("macbar: stopping process group {leader} failed: {err}"),
    }
}
