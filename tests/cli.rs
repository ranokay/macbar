use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("cli-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clear scratch");
    }
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn run(args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_macbar"))
        .args(args)
        .output()
        .expect("macbar runs")
}

#[test]
fn check_settings_prints_ok_for_a_valid_file() {
    let dir = scratch("valid");
    let path = dir.join("settings.json");
    fs::write(&path, include_str!("fixtures/settings.json")).expect("write settings");
    let output = run(&["--check-settings", path.to_str().expect("UTF-8 path")]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ok\n");
    assert!(output.stderr.is_empty());
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn check_settings_and_startup_name_the_invalid_field_and_exit_2() {
    let dir = scratch("invalid");
    let path = dir.join("settings.json");
    let invalid = include_str!("fixtures/settings.json")
        .replace("\"mac_minutes\": 15", "\"mac_minutes\": 10");
    fs::write(&path, &invalid).expect("write settings");
    let path = path.to_str().expect("UTF-8 path");

    let output = run(&["--check-settings", path]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("checks.mac_minutes"), "{stderr}");
    assert!(output.stdout.is_empty());

    let output = run(&["--mac", "/bin/true", "--checkout", ".", "--settings", path]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("checks.mac_minutes"), "{stderr}");
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn check_settings_needs_a_path() {
    let output = run(&["--check-settings"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--check-settings needs a path"), "{stderr}");
    assert!(stderr.contains("docs/settings.md"), "{stderr}");
}

#[test]
fn version_wins_anywhere_in_the_arguments() {
    for args in [
        vec!["--version"],
        vec!["--bogus", "--version"],
        vec!["--mac", "/bin/true", "--version"],
        vec!["--version", "--bogus"],
    ] {
        let output = run(&args);
        assert!(output.status.success(), "{args:?}: {output:?}");
        assert!(
            String::from_utf8_lossy(&output.stdout).starts_with("macbar "),
            "{args:?}: {output:?}"
        );
    }
}

#[test]
fn path_arguments_refuse_another_flag() {
    for flag in [
        "--mac",
        "--checkout",
        "--log",
        "--settings",
        "--check-settings",
    ] {
        let output = run(&[flag, "--bogus"]);
        assert_eq!(output.status.code(), Some(2), "{flag}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(&format!("{flag} needs a path")),
            "{flag}: {stderr}"
        );
    }
}
