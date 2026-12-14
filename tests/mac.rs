use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use macbar::mac::{Failure, Mac, Subcommand, interpret};
use macbar::report::{Updates, Verdict};

struct FakeMac {
    dir: PathBuf,
}

impl FakeMac {
    fn new(name: &str, script: &str) -> Self {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("mac-{name}"));
        if dir.exists() {
            fs::remove_dir_all(&dir).expect("clear scratch");
        }
        fs::create_dir_all(dir.join("checkout")).expect("checkout");
        let program = dir.join("mac");
        fs::write(&program, format!("#!/bin/sh\n{script}\n")).expect("script");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).expect("chmod");
        FakeMac { dir }
    }

    fn mac(&self, timeout: Duration) -> Mac {
        Mac {
            program: self.dir.join("mac"),
            checkout: self.dir.join("checkout"),
            timeout,
        }
    }
}

impl Drop for FakeMac {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.dir) {
            eprintln!("could not remove {}: {err}", self.dir.display());
        }
    }
}

#[test]
fn findings_exit_1_with_a_document() {
    let fake = FakeMac::new(
        "findings",
        r#"[ "$1 $2" = "doctor --json" ] || exit 9
[ "$(pwd -P)" = "$(cd "$(dirname "$0")/checkout" && pwd -P)" ] || exit 8
echo '[{"id":"taps","status":"warn","detail":"moved"}]'
exit 1"#,
    );
    let rows = fake.mac(Duration::from_secs(10)).doctor().expect("rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].status, Verdict::Warn);
}

#[test]
fn an_error_exit_names_the_first_stderr_line() {
    let fake = FakeMac::new(
        "error",
        r#"echo '{"prs":null,"commits_behind_main":null}'
echo 'gh: not signed in' >&2
echo '[mac:updates] ERROR task failed' >&2
exit 2"#,
    );
    assert_eq!(
        fake.mac(Duration::from_secs(10)).updates(),
        Err(Failure {
            subcommand: Subcommand::Updates,
            reason: "exit 2: gh: not signed in".to_owned(),
        })
    );
}

#[test]
fn a_command_that_hangs_is_stopped_and_reported() {
    let fake = FakeMac::new("hang", "sleep 30");
    let started = Instant::now();
    let failure = fake
        .mac(Duration::from_secs(1))
        .status()
        .expect_err("timeout");
    assert_eq!(failure.reason, "no answer after 1 s");
    assert!(started.elapsed() < Duration::from_secs(10));
}

#[test]
fn output_held_open_after_exit_is_reported_and_what_holds_it_is_stopped() {
    let fake = FakeMac::new(
        "held",
        r#"sleep 30 &
echo "$!" > "$(dirname "$0")/held.pid"
echo '{"prs":[],"commits_behind_main":0}'
exit 0"#,
    );
    let started = Instant::now();
    let failure = fake
        .mac(Duration::from_secs(10))
        .updates()
        .expect_err("output still open");
    assert_eq!(failure.reason, "output still open 1 s after it exited");
    assert!(started.elapsed() < Duration::from_secs(4));
    let held = fs::read_to_string(fake.dir.join("held.pid")).expect("pid");
    let gone = (0..20).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        !Command::new("/bin/kill")
            .args(["-0", held.trim()])
            .stderr(Stdio::null())
            .status()
            .expect("kill")
            .success()
    });
    assert!(gone, "sleep {} still runs", held.trim());
}

/// Whether `pid` is gone within `within`.
fn gone(pid: &str, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        let alive = Command::new("/bin/kill")
            .args(["-0", pid])
            .stderr(Stdio::null())
            .status()
            .expect("kill")
            .success();
        if !alive {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
fn a_command_that_ignores_sigterm_is_killed() {
    let fake = FakeMac::new(
        "stubborn",
        r#"trap '' TERM
echo "$$" > "$(dirname "$0")/stubborn.pid"
while :; do sleep 1; done"#,
    );
    let failure = fake
        .mac(Duration::from_secs(1))
        .status()
        .expect_err("timeout");
    assert_eq!(failure.reason, "no answer after 1 s");
    let pid = fs::read_to_string(fake.dir.join("stubborn.pid")).expect("pid");
    assert!(
        !gone(pid.trim(), Duration::from_secs(1)),
        "SIGTERM alone stopped {}",
        pid.trim()
    );
    assert!(
        gone(pid.trim(), Duration::from_secs(6)),
        "{} still runs after SIGKILL",
        pid.trim()
    );
}

#[test]
fn output_held_open_by_something_ignoring_sigterm_is_killed() {
    let fake = FakeMac::new(
        "stubborn-held",
        r#"(trap '' TERM; echo "$(sh -c 'echo $PPID')" > "$(dirname "$0")/held.pid"; while :; do sleep 1; done) &
echo '{"prs":[],"commits_behind_main":0}'
exit 0"#,
    );
    let failure = fake
        .mac(Duration::from_secs(10))
        .updates()
        .expect_err("output still open");
    assert_eq!(failure.reason, "output still open 1 s after it exited");
    let pid = fs::read_to_string(fake.dir.join("held.pid")).expect("pid");
    assert!(
        gone(pid.trim(), Duration::from_secs(6)),
        "{} still runs after SIGKILL",
        pid.trim()
    );
}

#[test]
fn a_missing_checkout_runs_nothing() {
    let fake = FakeMac::new("missing", "exit 0");
    let mut mac = fake.mac(Duration::from_secs(10));
    mac.checkout = fake.dir.join("gone");
    let failure = mac.status().expect_err("missing checkout");
    assert!(
        failure.reason.ends_with("gone is missing"),
        "{}",
        failure.reason
    );
}

#[test]
fn output_that_is_not_the_documented_shape_is_a_failure() {
    let reading: Result<Updates, Failure> = interpret(
        Subcommand::Updates,
        Some(0),
        br#"{"prs":[{"number":1}]}"#,
        b"",
    );
    let failure = reading.expect_err("shape");
    assert!(
        failure.reason.starts_with("unreadable output:"),
        "{}",
        failure.reason
    );
}

#[test]
fn the_inventory_is_read_and_another_version_refused() {
    let fixture = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fixtures/map/inventory.json"
    );
    let fake = FakeMac::new(
        "inventory",
        &format!(
            r#"[ "$1 $2" = "inventory --json" ] || exit 9
cat '{fixture}'"#
        ),
    );
    let inventory = fake
        .mac(Duration::from_secs(10))
        .inventory()
        .expect("inventory");
    assert_eq!(inventory.apps.len(), 24);
    assert_eq!(inventory.mcp_servers[0].agents.len(), 3);
    let fake = FakeMac::new(
        "inventory-v2",
        r#"echo '{"version":2,"apps":[],"settings":[],"agents":[],"mcpServers":[],"services":[]}'"#,
    );
    assert_eq!(
        fake.mac(Duration::from_secs(10)).inventory(),
        Err(Failure {
            subcommand: Subcommand::Inventory,
            reason: "inventory version 2, macbar reads 1".to_owned(),
        })
    );
}
