use std::path::{Path, PathBuf};
use std::time::Duration;

use macbar::settings::{
    Argv, ClickOpens, EditorCommand, EditorKind, GithubMinutes, IconStyle, Launch, MacMinutes,
    NonEmpty, QuietHours, RelativePath, Settings, TimeOfDay,
};
use serde_json::{Value, json};

fn valid() -> Value {
    serde_json::from_str(include_str!("fixtures/settings.json")).expect("settings fixture")
}

fn parse(value: &Value) -> Result<Settings, String> {
    Settings::parse(&value.to_string())
}

fn non_empty(value: &str) -> NonEmpty {
    NonEmpty::try_from(value.to_owned()).expect("a non-empty string")
}

fn open(target: &str) -> Launch {
    Launch::Open(non_empty(target))
}

fn run(argv: &[&str]) -> Launch {
    Launch::Run(
        Argv::try_from(argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>()).expect("argv"),
    )
}

fn relative(path: &str) -> RelativePath {
    RelativePath::try_from(PathBuf::from(path)).expect("a relative path")
}

fn time(text: &str) -> TimeOfDay {
    TimeOfDay::parse(text).expect("a valid time")
}

fn invalid(mutate: impl FnOnce(&mut Value), field: &str) {
    let mut value = valid();
    mutate(&mut value);
    let error = parse(&value).expect_err("the settings must be rejected");
    assert!(
        error.contains(field),
        "error {error:?} does not name {field}"
    );
}

fn invalid_at(mutate: impl FnOnce(&mut Value), prefix: &str) {
    let mut value = valid();
    mutate(&mut value);
    let error = parse(&value).expect_err("the settings must be rejected");
    assert!(
        error.starts_with(prefix),
        "error {error:?} does not start with {prefix:?}"
    );
}

#[test]
fn the_contract_parses_into_every_field() {
    let settings = parse(&valid()).expect("the fixture is valid");
    assert_eq!(settings.declared_in.to_string(), "modules/home/macbar.nix");
    assert_eq!(settings.checks.mac_minutes, MacMinutes::Fifteen);
    assert_eq!(settings.checks.github_minutes, GithubMinutes::Thirty);
    assert_eq!(
        settings.checks.mac_minutes.duration(),
        Duration::from_secs(15 * 60)
    );
    assert_eq!(
        settings.checks.github_minutes.duration(),
        Duration::from_secs(30 * 60)
    );
    assert!(settings.notify.doctor_fails);
    assert!(!settings.notify.doctor_warns);
    assert!(settings.notify.update_passing);
    assert!(settings.notify.login_waiting);
    assert_eq!(settings.notify.click_opens, ClickOpens::Map);
    assert_eq!(
        settings.notify.quiet_hours,
        Some(QuietHours {
            from: time("22:00"),
            to: time("08:00"),
        })
    );
    assert_eq!(settings.terminal.as_str(), "Warp");
    assert_eq!(
        settings.actions.get(macbar::menu::ActionName::Apply),
        &open("warp://tab_config/mac_apply?new_window=true")
    );
    assert_eq!(
        settings.actions.get(macbar::menu::ActionName::Doctor),
        &run(&[
            "/Applications/Rex.app/Contents/MacOS/rex",
            "run",
            "--",
            "mac",
            "doctor"
        ])
    );
    assert_eq!(settings.editor.kind, EditorKind::Vscode);
    assert_eq!(
        settings.editor.command.as_path(),
        Path::new("/etc/profiles/per-user/ranokay/bin/code")
    );
    assert_eq!(settings.icon, IconStyle::Template);
}

#[test]
fn quiet_hours_null_is_a_present_value() {
    let mut value = valid();
    value["notify"]["quiet_hours"] = Value::Null;
    let settings = parse(&value).expect("null quiet hours");
    assert_eq!(settings.notify.quiet_hours, None);
}

#[test]
fn without_a_file_the_defaults_are_exact() {
    let settings = Settings::default();
    assert_eq!(settings.declared_in, relative("modules/home/macbar.nix"));
    assert_eq!(settings.checks.mac_minutes, MacMinutes::Fifteen);
    assert_eq!(settings.checks.github_minutes, GithubMinutes::Thirty);
    assert!(settings.notify.doctor_fails);
    assert!(!settings.notify.doctor_warns);
    assert!(!settings.notify.update_passing);
    assert!(!settings.notify.login_waiting);
    assert_eq!(settings.notify.click_opens, ClickOpens::Map);
    assert_eq!(settings.notify.quiet_hours, None);
    assert_eq!(settings.terminal, non_empty("Warp"));
    for (name, url) in [
        (macbar::menu::ActionName::Apply, "mac_apply"),
        (macbar::menu::ActionName::Pull, "mac_pull"),
        (macbar::menu::ActionName::Diff, "mac_diff"),
        (macbar::menu::ActionName::Doctor, "mac_doctor"),
    ] {
        assert_eq!(
            settings.actions.get(name),
            &open(&format!("warp://tab_config/{url}?new_window=true"))
        );
    }
    assert_eq!(settings.editor.kind, EditorKind::Vscode);
    assert_eq!(
        settings.editor.command,
        EditorCommand::OnPath(non_empty("code"))
    );
    assert_eq!(settings.editor.command.as_path(), Path::new("code"));
    assert_eq!(settings.icon, IconStyle::Template);
}

#[test]
fn the_closed_values_are_validated_with_their_field_names() {
    invalid(
        |v| {
            v["checks"]["mac_minutes"] = json!(10);
        },
        "checks.mac_minutes",
    );
    invalid(
        |v| {
            v["checks"]["mac_minutes"] = json!("15");
        },
        "checks.mac_minutes",
    );
    invalid(
        |v| {
            v["checks"]["github_minutes"] = json!(45);
        },
        "checks.github_minutes",
    );
    invalid(
        |v| {
            v["notify"]["click_opens"] = json!("none");
        },
        "notify.click_opens",
    );
    invalid(
        |v| {
            v["editor"]["kind"] = json!("vim");
        },
        "editor.kind",
    );
    invalid(
        |v| {
            v["icon"] = json!("flat");
        },
        "icon",
    );
    invalid(
        |v| {
            v["terminal"] = json!("");
        },
        "terminal",
    );
    invalid(
        |v| {
            v["terminal"] = json!("   ");
        },
        "terminal",
    );
    invalid(
        |v| {
            v["declared_in"] = json!("/etc/macbar.nix");
        },
        "declared_in",
    );
    invalid(
        |v| {
            v["declared_in"] = json!("../macbar.nix");
        },
        "declared_in",
    );
    invalid(
        |v| {
            v["notify"]["quiet_hours"]["from"] = json!("25:00");
        },
        "notify.quiet_hours.from",
    );
    invalid(
        |v| {
            v["notify"]["quiet_hours"]["to"] = json!("8:00");
        },
        "notify.quiet_hours.to",
    );
    invalid(
        |v| {
            v["notify"]["quiet_hours"]["extra"] = json!(true);
        },
        "extra",
    );
    invalid(
        |v| {
            v["notify"]["quiet_hours"] = json!("22:00");
        },
        "notify.quiet_hours",
    );
}

#[test]
fn every_action_is_exactly_one_of_open_or_run() {
    invalid(
        |v| {
            v["actions"]["apply"] = json!({"open": "warp://a", "run": ["/bin/true"]});
        },
        "actions.apply",
    );
    invalid(
        |v| {
            v["actions"]["apply"] = json!({});
        },
        "actions.apply",
    );
    invalid(
        |v| {
            v["actions"]["apply"] = json!({"open": ""});
        },
        "actions.apply.open",
    );
    invalid(
        |v| {
            v["actions"]["apply"] = json!({"open": 5});
        },
        "actions.apply.open",
    );
    invalid(
        |v| {
            v["actions"]["apply"] = json!({"run": []});
        },
        "actions.apply.run",
    );
    invalid(
        |v| {
            v["actions"]["apply"] = json!({"run": ["rex", "run"]});
        },
        "actions.apply.run",
    );
    invalid(
        |v| {
            v["actions"]["pull"] = json!({"run": "/bin/true"});
        },
        "actions.pull.run",
    );
    invalid(
        |v| {
            v["actions"]["diff"] = json!({"start": "/bin/true"});
        },
        "actions.diff",
    );
    let duplicate = include_str!("fixtures/settings.json").replace(
        "\"open\": \"warp://tab_config/mac_apply?new_window=true\"",
        "\"open\": \"a\", \"open\": \"b\"",
    );
    let error = Settings::parse(&duplicate).expect_err("duplicate open");
    assert!(error.contains("actions.apply"), "{error}");
}

#[test]
fn an_action_cannot_declare_both_open_and_run() {
    let mut value = valid();
    value["actions"]["doctor"] = json!({
        "open": "warp://tab_config/mac_doctor?new_window=true",
        "run": ["/Applications/Rex.app/Contents/MacOS/rex", "run", "--", "mac", "doctor"],
    });
    let error = parse(&value).expect_err("both open and run");
    assert!(error.contains("actions.doctor"), "{error}");
}

#[test]
fn unknown_and_missing_fields_are_rejected() {
    invalid(
        |v| {
            v["extra"] = json!(true);
        },
        "extra",
    );
    invalid(
        |v| {
            v.as_object_mut().expect("object").remove("checks");
        },
        "checks",
    );
    invalid(
        |v| {
            v["checks"]["extra"] = json!(1);
        },
        "extra",
    );
    invalid(
        |v| {
            v["notify"]
                .as_object_mut()
                .expect("notify object")
                .remove("quiet_hours");
        },
        "quiet_hours",
    );
    invalid(
        |v| {
            v["editor"]["command"] = json!("code");
        },
        "editor.command",
    );
    invalid(
        |v| {
            v["editor"]["extra"] = json!(true);
        },
        "extra",
    );
    let missing = r#"{"declared_in":"x"}"#;
    let error = Settings::parse(missing).expect_err("missing fields");
    assert!(error.contains("missing field `checks`"), "{error}");
    invalid(
        |v| {
            v["notify"]["doctor_fails"] = json!(1);
        },
        "notify.doctor_fails",
    );
    invalid(
        |v| {
            v["notify"]["quiet_hours"]["from"] = json!(2200);
        },
        "notify.quiet_hours.from",
    );
    invalid(
        |v| {
            v["checks"] = json!(5);
        },
        "checks",
    );
    invalid(
        |v| {
            v["notify"] = json!(5);
        },
        "notify",
    );
    invalid(
        |v| {
            v["actions"] = json!(5);
        },
        "actions",
    );
    invalid(
        |v| {
            v["editor"] = json!(5);
        },
        "editor",
    );
    invalid(
        |v| {
            v["editor"]["kind"] = json!(5);
        },
        "editor.kind",
    );
    invalid(
        |v| {
            v["editor"]["command"] = json!("code");
        },
        "editor.command",
    );
    invalid(
        |v| {
            v["icon"] = json!(5);
        },
        "icon",
    );
}

#[test]
fn try_from_errors_name_the_field_path() {
    invalid_at(
        |v| {
            v["checks"]["mac_minutes"] = json!(7);
        },
        "checks.mac_minutes: ",
    );
    invalid_at(
        |v| {
            v["notify"]["quiet_hours"]["from"] = json!("25:00");
        },
        "notify.quiet_hours.from: ",
    );
    invalid_at(
        |v| {
            v["declared_in"] = json!("../macbar.nix");
        },
        "declared_in: ",
    );
    invalid_at(
        |v| {
            v["editor"]["command"] = json!("code");
        },
        "editor.command: ",
    );
    invalid_at(
        |v| {
            v["terminal"] = json!("");
        },
        "terminal: ",
    );
    invalid_at(
        |v| {
            v["actions"]["apply"] = json!({"run": ["rex", "run"]});
        },
        "actions.apply.run: ",
    );
}

#[test]
fn quiet_hours_with_equal_ends_are_rejected() {
    let mut value = valid();
    value["notify"]["quiet_hours"] = json!({"from": "22:00", "to": "22:00"});
    let error = parse(&value).expect_err("equal quiet hours");
    assert!(error.starts_with("notify.quiet_hours: "), "{error}");
    assert!(error.contains("different"), "{error}");
}

#[test]
fn loading_a_missing_file_names_the_path() {
    let path = PathBuf::from("/nonexistent/macbar-settings.json");
    let error = Settings::load(&path).expect_err("missing file");
    assert!(error.contains("macbar-settings.json"), "{error}");
}
