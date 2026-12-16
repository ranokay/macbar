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

fn checkout_with(name: &str, preferences: Option<&str>) -> (PathBuf, PathBuf) {
    let dir = scratch(name);
    let checkout = dir.join("dotfiles");
    let preferences_path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(preferences_path.parent().expect("parent")).expect("checkout");
    if let Some(text) = preferences {
        fs::write(&preferences_path, text).expect("preferences");
    }
    (dir, checkout)
}

fn declared_path(dir: &std::path::Path) -> PathBuf {
    let path = dir.join("declared.json");
    fs::write(&path, include_str!("settings/declared.json")).expect("declared");
    path
}

#[test]
fn check_settings_prints_ok_for_both_valid_files() {
    let (dir, checkout) = checkout_with("valid", Some(include_str!("settings/preferences.json")));
    let declared = declared_path(&dir);
    let output = run(&[
        "--check-settings",
        declared.to_str().expect("UTF-8 path"),
        "--checkout",
        checkout.to_str().expect("UTF-8 path"),
    ]);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ok\n");
    assert!(output.stderr.is_empty());
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn check_settings_reports_invalid_declared_settings_and_startup_exits_2() {
    let (dir, checkout) = checkout_with(
        "invalid-declared",
        Some(include_str!("settings/preferences.json")),
    );
    let path = dir.join("declared.json");
    let invalid = include_str!("settings/declared.json").replace(
        "\"bundle_id\": \"dev.warp.Warp-Stable\"",
        "\"bundle_id\": \"\"",
    );
    fs::write(&path, &invalid).expect("write declared");
    let path = path.to_str().expect("UTF-8 path");
    let output = run(&[
        "--check-settings",
        path,
        "--checkout",
        checkout.to_str().expect("UTF-8 path"),
    ]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("bundle_id"), "{stderr}");
    assert!(output.stdout.is_empty());

    let output = run(&[
        "--mac",
        "/bin/true",
        "--checkout",
        checkout.to_str().expect("UTF-8 path"),
        "--settings",
        path,
    ]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("bundle_id"), "{stderr}");
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn check_settings_reports_missing_and_invalid_preferences() {
    let (dir, checkout) = checkout_with("missing-preferences", None);
    let declared = declared_path(&dir);
    let checkout_arg = checkout.to_str().expect("UTF-8 path");
    let declared_arg = declared.to_str().expect("UTF-8 path");
    let output = run(&["--check-settings", declared_arg, "--checkout", checkout_arg]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("macbar.json"), "{stderr}");
    assert!(stderr.contains("No such file"), "{stderr}");
    assert!(output.stdout.is_empty());

    fs::create_dir_all(checkout.join("modules/home")).expect("preferences dir");
    let preferences = checkout.join("modules/home/macbar.json");
    fs::write(
        &preferences,
        include_str!("settings/preferences.json")
            .replace("\"mac_minutes\": 15", "\"mac_minutes\": 10"),
    )
    .expect("invalid preferences");
    let output = run(&["--check-settings", declared_arg, "--checkout", checkout_arg]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("checks.mac_minutes"), "{stderr}");

    fs::write(
        &preferences,
        include_str!("settings/preferences.json")
            .replace("\"terminal\": \"Warp\"", "\"terminal\": \"iTerm\""),
    )
    .expect("unknown terminal");
    let output = run(&["--check-settings", declared_arg, "--checkout", checkout_arg]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("terminal"), "{stderr}");
    assert!(stderr.contains("iTerm"), "{stderr}");
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn check_settings_needs_its_path_and_checkout_together() {
    let output = run(&["--check-settings"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--check-settings needs a path"), "{stderr}");
    assert!(stderr.contains("docs/settings.md"), "{stderr}");

    let output = run(&["--check-settings", "declared.json"]);
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("--checkout"), "{stderr}");

    let (dir, checkout) =
        checkout_with("combined", Some(include_str!("settings/preferences.json")));
    let declared = declared_path(&dir);
    let declared_arg = declared.to_str().expect("UTF-8 path");
    let checkout_arg = checkout.to_str().expect("UTF-8 path");
    for extra in [
        vec!["--mac", "/bin/true"],
        vec!["--log", "macbar.log"],
        vec!["--settings", declared_arg],
    ] {
        let mut args = vec!["--check-settings", declared_arg, "--checkout", checkout_arg];
        args.extend(extra.iter());
        let output = run(&args);
        assert_eq!(output.status.code(), Some(2), "{extra:?}: {output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains("--check-settings takes only --checkout"),
            "{extra:?}: {stderr}"
        );
    }
    fs::remove_dir_all(&dir).expect("clean up");
}

#[test]
fn version_wins_anywhere_in_the_arguments() {
    for args in [
        vec!["--version"],
        vec!["--bogus", "--version"],
        vec!["--mac", "/bin/true", "--version"],
        vec!["--version", "--bogus"],
        vec!["--check-settings", "x", "--version"],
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
