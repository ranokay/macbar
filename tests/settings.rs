use std::path::Path;

use macbar::settings::{
    Argv, ClickOpens, Declared, Editor, EditorRun, GithubMinutes, IconStyle, Launch, MacMinutes,
    NonEmpty, Preferences, QuietHours, RelativePath, Settings, TimeOfDay,
};
use serde_json::{Value, json};

fn declared_value() -> Value {
    serde_json::from_str(include_str!("settings/declared.json")).expect("declared fixture")
}

fn preferences_value() -> Value {
    serde_json::from_str(include_str!("settings/preferences.json")).expect("preferences fixture")
}

fn parse_declared_value(value: &Value) -> Result<Declared, String> {
    Declared::parse(&value.to_string())
}

fn parse_preferences_value(value: &Value) -> Result<Preferences, String> {
    Preferences::parse(&value.to_string())
}

fn non_empty(value: &str) -> NonEmpty {
    NonEmpty::try_from(value.to_owned()).expect("a non-empty string")
}

fn invalid_declared(mutate: impl FnOnce(&mut Value), field: &str) {
    let mut value = declared_value();
    mutate(&mut value);
    let error = parse_declared_value(&value).expect_err("the declared settings must be rejected");
    assert!(
        error.contains(field),
        "error {error:?} does not name {field}"
    );
}

fn invalid_preferences(mutate: impl FnOnce(&mut Value), field: &str) {
    let mut value = preferences_value();
    mutate(&mut value);
    let error = parse_preferences_value(&value).expect_err("the preferences must be rejected");
    assert!(
        error.contains(field),
        "error {error:?} does not name {field}"
    );
}

#[test]
fn the_declared_fixture_parses_into_every_field() {
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("fixture");
    assert_eq!(declared.preferences.to_string(), "modules/home/macbar.json");
    assert_eq!(declared.terminals.len(), 2);
    let terminal = &declared.terminals["Terminal"];
    assert_eq!(terminal.bundle_id, "com.apple.Terminal");
    assert_eq!(
        terminal.actions.get(macbar::menu::ActionName::Apply),
        &Launch::Run(
            Argv::try_from(
                [
                    "/usr/bin/open",
                    "-a",
                    "Terminal",
                    "/path/to/mac-apply.command"
                ]
                .map(str::to_owned)
                .to_vec()
            )
            .expect("argv")
        )
    );
    let warp = &declared.terminals["Warp"];
    assert_eq!(warp.bundle_id, "dev.warp.Warp-Stable");
    assert_eq!(
        warp.actions.get(macbar::menu::ActionName::Doctor),
        &Launch::Open(non_empty("warp://tab_config/mac_doctor?new_window=true"))
    );
    assert_eq!(declared.editors.len(), 2);
    let code = &declared.editors["VS Code"];
    assert_eq!(code.bundle_id, "com.microsoft.VSCode");
    assert_eq!(code.run.program, Path::new("/usr/bin/open"));
    assert_eq!(
        code.run.args,
        [
            "-n",
            "-b",
            "com.microsoft.VSCode",
            "--args",
            "--goto",
            "{file}"
        ]
    );
    let zed = &declared.editors["Zed"];
    assert_eq!(zed.bundle_id, "dev.zed.Zed");
    assert_eq!(zed.run.program, Path::new("/usr/bin/open"));
    assert_eq!(zed.run.args, ["zed://file{file}"]);
}

#[test]
fn the_preferences_fixture_round_trips_byte_for_byte() {
    let text = include_str!("settings/preferences.json");
    let preferences = Preferences::parse(text).expect("preferences fixture");
    assert_eq!(preferences.icon, IconStyle::Template);
    assert_eq!(preferences.checks.mac_minutes, MacMinutes::Fifteen);
    assert_eq!(preferences.checks.github_minutes, GithubMinutes::Thirty);
    assert!(preferences.notify.doctor_fails);
    assert!(!preferences.notify.doctor_warns);
    assert!(!preferences.notify.update_passing);
    assert!(preferences.notify.login_waiting);
    assert_eq!(preferences.notify.click_opens, ClickOpens::Map);
    assert_eq!(
        preferences.notify.quiet_hours,
        QuietHours {
            enabled: false,
            from: TimeOfDay::parse("22:00").expect("time"),
            to: TimeOfDay::parse("08:00").expect("time"),
        }
    );
    assert_eq!(preferences.terminal.as_str(), "Warp");
    assert_eq!(preferences.editor.as_str(), "VS Code");
    assert_eq!(preferences.to_json(), text);
    assert_eq!(preferences.to_json().as_bytes(), text.as_bytes());
    let reparsed = Preferences::parse(&preferences.to_json()).expect("round trip");
    assert_eq!(reparsed, preferences);
    let value: Value = serde_json::from_str(text).expect("fixture value");
    assert_eq!(preferences.to_value(), value);
}

#[test]
fn without_a_file_the_defaults_are_exact() {
    let settings = Settings::default();
    let declared = settings.declared();
    assert_eq!(
        declared.preferences,
        RelativePath::try_from(std::path::PathBuf::from("modules/home/macbar.json"))
            .expect("relative path")
    );
    assert_eq!(declared.terminals.keys().collect::<Vec<_>>(), vec!["Warp"]);
    let warp = settings.terminal();
    assert_eq!(warp.bundle_id, "dev.warp.Warp-Stable");
    for (name, url) in [
        (macbar::menu::ActionName::Apply, "mac_apply"),
        (macbar::menu::ActionName::Pull, "mac_pull"),
        (macbar::menu::ActionName::Diff, "mac_diff"),
        (macbar::menu::ActionName::Doctor, "mac_doctor"),
    ] {
        assert_eq!(
            warp.actions.get(name),
            &Launch::Open(non_empty(&format!(
                "warp://tab_config/{url}?new_window=true"
            )))
        );
    }
    assert_eq!(
        declared.editors.keys().collect::<Vec<_>>(),
        vec!["VS Code", "Zed"]
    );
    let code = &declared.editors["VS Code"];
    assert_eq!(code.bundle_id, "com.microsoft.VSCode");
    assert_eq!(
        code.run.args,
        [
            "-n",
            "-b",
            "com.microsoft.VSCode",
            "--args",
            "--goto",
            "{file}"
        ]
    );
    let zed = &declared.editors["Zed"];
    assert_eq!(zed.bundle_id, "dev.zed.Zed");
    assert_eq!(zed.run.args, ["zed://file{file}"]);

    assert_eq!(settings.terminal_name(), "Warp");
    assert_eq!(settings.editor_name(), "VS Code");
    let preferences = settings.preferences();
    assert_eq!(preferences.icon, IconStyle::Template);
    assert_eq!(preferences.checks.mac_minutes, MacMinutes::Fifteen);
    assert_eq!(preferences.checks.github_minutes, GithubMinutes::Thirty);
    assert!(preferences.notify.doctor_fails);
    assert!(!preferences.notify.doctor_warns);
    assert!(!preferences.notify.update_passing);
    assert!(preferences.notify.login_waiting);
    assert_eq!(preferences.notify.click_opens, ClickOpens::Map);
    assert!(!preferences.notify.quiet_hours.enabled);
    assert_eq!(
        preferences.notify.quiet_hours.from,
        TimeOfDay::parse("22:00").expect("time")
    );
    assert_eq!(
        preferences.notify.quiet_hours.to,
        TimeOfDay::parse("08:00").expect("time")
    );
    assert_eq!(
        preferences.to_json(),
        include_str!("settings/preferences.json")
    );
}

#[test]
fn defaults_pick_the_first_declared_terminal_and_editor_when_defaults_are_missing() {
    let mut value = declared_value();
    value["terminals"] = json!({
        "Zulu": value["terminals"]["Warp"].clone(),
        "Alpha": value["terminals"]["Terminal"].clone(),
    });
    value["editors"] = json!({
        "Nano": value["editors"]["VS Code"].clone(),
    });
    let declared = parse_declared_value(&value).expect("declared");
    let preferences = declared.default_preferences();
    assert_eq!(preferences.terminal.as_str(), "Alpha");
    assert_eq!(preferences.editor.as_str(), "Nano");
}

#[test]
fn declared_settings_are_strict() {
    invalid_declared(
        |v| {
            v["extra"] = json!(true);
        },
        "extra",
    );
    invalid_declared(
        |v| {
            v.as_object_mut().expect("object").remove("preferences");
        },
        "preferences",
    );
    invalid_declared(
        |v| {
            v["preferences"] = json!("/etc/macbar.json");
        },
        "preferences",
    );
    invalid_declared(
        |v| {
            v["preferences"] = json!("../macbar.json");
        },
        "preferences",
    );
    invalid_declared(
        |v| {
            v["terminals"] = json!({});
        },
        "terminals",
    );
    invalid_declared(
        |v| {
            v["editors"] = json!({});
        },
        "editors",
    );
    invalid_declared(
        |v| {
            v["terminals"] = json!({"   ": v["terminals"]["Warp"].clone()});
        },
        "terminals",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["extra"] = json!(true);
        },
        "extra",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]
                .as_object_mut()
                .expect("terminal")
                .remove("bundle_id");
        },
        "bundle_id",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["bundle_id"] = json!("");
        },
        "bundle_id",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"] = json!({});
        },
        "actions",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] =
                json!({"open": "warp://a", "run": ["/bin/true"]});
        },
        "actions.apply",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({});
        },
        "actions.apply",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({"open": ""});
        },
        "actions.apply.open",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({"open": 5});
        },
        "actions.apply.open",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({"run": []});
        },
        "actions.apply.run",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({"run": ["rex", "run"]});
        },
        "actions.apply.run",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["pull"] = json!({"run": "/bin/true"});
        },
        "actions.pull.run",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["diff"] = json!({"start": "/bin/true"});
        },
        "actions.diff",
    );
    invalid_declared(
        |v| {
            v["terminals"]["Warp"]["actions"]["apply"] = json!({"run": ["/bin/true", 1]});
        },
        "actions.apply.run",
    );
    let duplicate = include_str!("settings/declared.json").replace(
        "\"open\": \"warp://tab_config/mac_apply?new_window=true\"",
        "\"open\": \"a\", \"open\": \"b\"",
    );
    let error = Declared::parse(&duplicate).expect_err("duplicate open");
    assert!(error.contains("actions.apply"), "{error}");
    let duplicate_name = include_str!("settings/declared.json").replace(
        "\"Terminal\": {",
        "\"Warp\": {\"bundle_id\": \"x\", \"actions\": {\"apply\": {\"open\": \"a\"}, \"pull\": {\"open\": \"a\"}, \"diff\": {\"open\": \"a\"}, \"doctor\": {\"open\": \"a\"}}}, \"Terminal\": {",
    );
    let error = Declared::parse(&duplicate_name).expect_err("duplicate terminal name");
    assert!(error.contains("terminals"), "{error}");
    let trailing = format!("{}\n{{", include_str!("settings/declared.json"));
    assert!(Declared::parse(&trailing).is_err());
}

#[test]
fn editor_runs_require_an_absolute_program_and_exactly_one_file_placeholder() {
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]
                .as_object_mut()
                .expect("editor")
                .remove("bundle_id");
        },
        "bundle_id",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["bundle_id"] = json!("");
        },
        "bundle_id",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]
                .as_object_mut()
                .expect("editor")
                .remove("run");
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["run"] = json!([]);
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["run"] = json!(["open", "{file}"]);
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["run"] = json!(["/usr/bin/open", "--goto"]);
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["run"] = json!(["/usr/bin/open", "{file}", "{file}"]);
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["run"] = json!("/usr/bin/open {file}");
        },
        "run",
    );
    invalid_declared(
        |v| {
            v["editors"]["VS Code"]["extra"] = json!(true);
        },
        "extra",
    );
    assert_eq!(
        EditorRun::try_from(vec!["/usr/bin/open".to_owned()]).expect_err("no placeholder"),
        "expected exactly one argument containing {file}, got 0"
    );
    assert_eq!(
        EditorRun::try_from(vec![
            "/usr/bin/open".to_owned(),
            "{file}".to_owned(),
            "{file}".to_owned()
        ])
        .expect_err("two placeholders"),
        "expected exactly one argument containing {file}, got 2"
    );
}

#[test]
fn preferences_are_strict_with_field_names() {
    invalid_preferences(
        |v| {
            v["extra"] = json!(true);
        },
        "extra",
    );
    invalid_preferences(
        |v| {
            v.as_object_mut().expect("object").remove("icon");
        },
        "icon",
    );
    invalid_preferences(
        |v| {
            v["icon"] = json!("flat");
        },
        "icon",
    );
    invalid_preferences(
        |v| {
            v["icon"] = json!(5);
        },
        "icon",
    );
    invalid_preferences(
        |v| {
            v.as_object_mut().expect("object").remove("checks");
        },
        "checks",
    );
    invalid_preferences(
        |v| {
            v["checks"]["mac_minutes"] = json!(10);
        },
        "checks.mac_minutes",
    );
    invalid_preferences(
        |v| {
            v["checks"]["mac_minutes"] = json!("15");
        },
        "checks.mac_minutes",
    );
    invalid_preferences(
        |v| {
            v["checks"]["github_minutes"] = json!(45);
        },
        "checks.github_minutes",
    );
    invalid_preferences(
        |v| {
            v["checks"]["extra"] = json!(1);
        },
        "extra",
    );
    invalid_preferences(
        |v| {
            v.as_object_mut().expect("object").remove("notify");
        },
        "notify",
    );
    invalid_preferences(
        |v| {
            v["notify"]
                .as_object_mut()
                .expect("notify")
                .remove("doctor_fails");
        },
        "doctor_fails",
    );
    invalid_preferences(
        |v| {
            v["notify"]["doctor_fails"] = json!(1);
        },
        "notify.doctor_fails",
    );
    invalid_preferences(
        |v| {
            v["notify"]["click_opens"] = json!("none");
        },
        "notify.click_opens",
    );
    invalid_preferences(
        |v| {
            v["notify"]
                .as_object_mut()
                .expect("notify")
                .remove("quiet_hours");
        },
        "quiet_hours",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"] = json!("22:00");
        },
        "notify.quiet_hours",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"]["extra"] = json!(true);
        },
        "extra",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"]
                .as_object_mut()
                .expect("quiet")
                .remove("enabled");
        },
        "enabled",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"]["from"] = json!("25:00");
        },
        "notify.quiet_hours.from",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"]["to"] = json!("8:00");
        },
        "notify.quiet_hours.to",
    );
    invalid_preferences(
        |v| {
            v["notify"]["quiet_hours"]["from"] = json!(2200);
        },
        "notify.quiet_hours.from",
    );
    invalid_preferences(
        |v| {
            v.as_object_mut().expect("object").remove("terminal");
        },
        "terminal",
    );
    invalid_preferences(
        |v| {
            v["terminal"] = json!("");
        },
        "terminal",
    );
    invalid_preferences(
        |v| {
            v["terminal"] = json!("   ");
        },
        "terminal",
    );
    invalid_preferences(
        |v| {
            v["editor"] = json!("");
        },
        "editor",
    );
    invalid_preferences(
        |v| {
            v["notify"] = json!(5);
        },
        "notify",
    );
    invalid_preferences(
        |v| {
            v["checks"] = json!(5);
        },
        "checks",
    );
    let missing = r#"{"icon":"template"}"#;
    let error = Preferences::parse(missing).expect_err("missing fields");
    assert!(error.contains("missing field"), "{error}");
    let trailing = format!("{}\n{{", include_str!("settings/preferences.json"));
    assert!(Preferences::parse(&trailing).is_err());
    let duplicate = include_str!("settings/preferences.json").replace(
        "\"icon\": \"template\",",
        "\"icon\": \"template\", \"icon\": \"colour\",",
    );
    let error = Preferences::parse(&duplicate).expect_err("duplicate icon");
    assert!(error.contains("icon"), "{error}");
}

#[test]
fn equal_quiet_hours_parse_and_mean_the_whole_day() {
    let mut value = preferences_value();
    value["notify"]["quiet_hours"] = json!({
        "enabled": true,
        "from": "22:00",
        "to": "22:00",
    });
    let preferences = parse_preferences_value(&value).expect("equal quiet hours are valid");
    let quiet = preferences.notify.quiet_hours;
    for time in ["00:00", "07:59", "12:00", "21:59", "22:00", "23:59"] {
        assert!(
            quiet.contains(TimeOfDay::parse(time).expect("time")),
            "{time}"
        );
        assert!(
            preferences
                .notify
                .is_quiet(TimeOfDay::parse(time).expect("time")),
            "{time}"
        );
    }
    value["notify"]["quiet_hours"]["enabled"] = json!(false);
    let off = parse_preferences_value(&value).expect("quiet hours off");
    assert!(
        !off.notify
            .is_quiet(TimeOfDay::parse("22:00").expect("time")),
        "disabled quiet hours are never quiet"
    );
}

#[test]
fn settings_checks_the_selected_terminal_and_editor_exist() {
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("declared");
    let mut preferences =
        Preferences::parse(include_str!("settings/preferences.json")).expect("preferences");
    preferences.terminal = non_empty("iTerm");
    let error = Settings::new(declared.clone(), preferences).expect_err("unknown terminal");
    assert!(error.contains("terminal"), "{error}");
    assert!(error.contains("iTerm"), "{error}");
    let mut preferences =
        Preferences::parse(include_str!("settings/preferences.json")).expect("preferences");
    preferences.editor = non_empty("Sublime");
    let error = Settings::new(declared.clone(), preferences).expect_err("unknown editor");
    assert!(error.contains("editor"), "{error}");
    assert!(error.contains("Sublime"), "{error}");

    let preferences =
        Preferences::parse(include_str!("settings/preferences.json")).expect("preferences");
    let settings = Settings::new(declared, preferences).expect("valid settings");
    assert_eq!(settings.terminal(), &settings.declared().terminals["Warp"]);
    assert_eq!(settings.editor(), &settings.declared().editors["VS Code"]);
    assert_eq!(settings.terminal_name(), "Warp");
    assert_eq!(settings.editor_name(), "VS Code");
}

#[test]
fn loading_a_missing_file_names_the_path() {
    let path = std::path::PathBuf::from("/nonexistent/macbar-declared.json");
    let error = Declared::load(&path).expect_err("missing declared file");
    assert!(error.contains("macbar-declared.json"), "{error}");
    let error = Preferences::load(&path).expect_err("missing preferences file");
    assert!(error.contains("macbar-declared.json"), "{error}");
    let checkout = std::path::PathBuf::from("/nonexistent/macbar-checkout");
    let error = Settings::load(&path, &checkout).expect_err("missing declared file");
    assert!(error.contains("macbar-declared.json"), "{error}");
}

#[test]
fn editor_argv_replaces_the_file_placeholder_for_vscode_and_zed() {
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("declared");
    let path = Path::new("/Users/me/dotfiles/modules/darwin/homebrew.nix");

    let code = declared.editors["VS Code"].argv(path, Some(105)).args;
    assert_eq!(
        code,
        [
            std::ffi::OsString::from("-n"),
            std::ffi::OsString::from("-b"),
            std::ffi::OsString::from("com.microsoft.VSCode"),
            std::ffi::OsString::from("--args"),
            std::ffi::OsString::from("--goto"),
            std::ffi::OsString::from("/Users/me/dotfiles/modules/darwin/homebrew.nix:105"),
        ]
    );
    let code = declared.editors["VS Code"].argv(path, None);
    assert_eq!(code.program, Path::new("/usr/bin/open"));
    assert_eq!(
        code.args.last().map(|arg| arg.to_str()),
        Some(Some("/Users/me/dotfiles/modules/darwin/homebrew.nix"))
    );

    let zed = declared.editors["Zed"].argv(path, Some(105));
    assert_eq!(zed.program, Path::new("/usr/bin/open"));
    assert_eq!(
        zed.args,
        [std::ffi::OsString::from(
            "zed://file/Users/me/dotfiles/modules/darwin/homebrew.nix:105"
        )]
    );
    let zed = declared.editors["Zed"].argv(path, None);
    assert_eq!(
        zed.args,
        [std::ffi::OsString::from(
            "zed://file/Users/me/dotfiles/modules/darwin/homebrew.nix"
        )]
    );
}

#[test]
fn editor_argv_drops_the_line_when_the_path_holds_a_colon() {
    let declared = Declared::parse(include_str!("settings/declared.json")).expect("declared");
    let path = Path::new("/Users/me/work:12/flake.nix");
    let code = declared.editors["VS Code"].argv(path, Some(3));
    assert_eq!(
        code.args.last().map(|arg| arg.to_str()),
        Some(Some("/Users/me/work:12/flake.nix"))
    );
    let zed = declared.editors["Zed"].argv(path, Some(3));
    assert_eq!(
        zed.args,
        [std::ffi::OsString::from(
            "zed://file/Users/me/work:12/flake.nix"
        )]
    );
}

#[test]
fn editor_and_argv_types_are_reusable() {
    let editor = Editor {
        bundle_id: non_empty("test.editor"),
        run: EditorRun::try_from(vec![
            "/usr/bin/open".to_owned(),
            "test://file{file}".to_owned(),
        ])
        .expect("run"),
    };
    let argv = editor.argv(Path::new("/tmp/a.nix"), Some(7));
    assert_eq!(editor.program(), Path::new("/usr/bin/open"));
    assert_eq!(
        argv.args,
        [std::ffi::OsString::from("test://file/tmp/a.nix:7")]
    );
}
