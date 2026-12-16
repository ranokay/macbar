use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use macbar::mac::{Failure, Subcommand, interpret};
use macbar::menu::{
    self, Action, ActionName, Entry, Row, SUBTITLE_WIDTH, Tone, WIDTH, terminal_action,
    terminal_command,
};
use macbar::report::{Checks, UpdatePr, Updates};
use macbar::settings::{Argv, Declared, Launch, NonEmpty, Preferences, Settings};
use macbar::signals::{Light, Signals};

fn open(target: &str) -> Launch {
    Launch::Open(NonEmpty::try_from(target.to_owned()).expect("a non-empty target"))
}

fn run(argv: &[&str]) -> Launch {
    Launch::Run(
        Argv::try_from(argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>()).expect("argv"),
    )
}

fn fixture(scenario: &str, subcommand: Subcommand) -> (Option<i32>, Vec<u8>, Vec<u8>) {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(scenario);
    let name = subcommand.name();
    let stdout = fs::read(dir.join(format!("{name}.json"))).expect("fixture output");
    let code = fs::read_to_string(dir.join(format!("{name}.exit")))
        .map(|code| code.trim().parse().expect("fixture exit code"))
        .unwrap_or(0);
    let stderr = fs::read(dir.join(format!("{name}.stderr"))).unwrap_or_default();
    (Some(code), stdout, stderr)
}

fn signals(scenario: &str) -> Signals {
    let read = |subcommand| fixture(scenario, subcommand);
    let (code, out, err) = read(Subcommand::Status);
    let status = interpret(Subcommand::Status, code, &out, &err);
    let (code, out, err) = read(Subcommand::Doctor);
    let doctor = interpret(Subcommand::Doctor, code, &out, &err);
    let (code, out, err) = read(Subcommand::Updates);
    let updates = interpret(Subcommand::Updates, code, &out, &err);
    Signals {
        status: Some(status),
        doctor: Some(doctor),
        updates: Some(updates),
        checked_at: Some(now() - Duration::from_secs(5 * 60)),
        checking: false,
    }
}

fn signals_clear() -> Signals {
    signals("clear")
}

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

#[derive(Clone, Copy)]
struct RowRef<'a> {
    label: &'a str,
    symbol: Option<&'static str>,
    tone: Option<Tone>,
    value: Option<&'a str>,
    action: Option<&'a Action>,
    shortcut: Option<char>,
    bold: bool,
    enabled: bool,
    submenu: &'a [Entry],
}

fn row_ref(row: &Row) -> RowRef<'_> {
    RowRef {
        label: &row.label,
        symbol: row.symbol,
        tone: row.tone,
        value: row.value.as_deref(),
        action: row.action.as_ref(),
        shortcut: row.shortcut,
        bold: row.bold,
        enabled: row.enabled,
        submenu: &row.submenu,
    }
}

fn rows<'a>(entries: &'a [Entry]) -> impl Iterator<Item = RowRef<'a>> {
    entries.iter().filter_map(|entry| match entry {
        Entry::Row(row) => Some(row_ref(row)),
        _ => None,
    })
}

fn row<'a>(entries: &'a [Entry], label: &str) -> RowRef<'a> {
    rows(entries)
        .find(|row| row.label == label)
        .unwrap_or_else(|| panic!("no row labelled {label}"))
}

fn row_starting<'a>(entries: &'a [Entry], prefix: &str) -> RowRef<'a> {
    rows(entries)
        .find(|row| row.label.starts_with(prefix))
        .unwrap_or_else(|| panic!("no row starting with {prefix}"))
}

fn has_row_starting(entries: &[Entry], prefix: &str) -> bool {
    entries
        .iter()
        .any(|entry| matches!(entry, Entry::Row(row) if row.label.starts_with(prefix)))
}

fn header(entries: &[Entry]) -> (&str, &str) {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Header {
                title, subtitle, ..
            } => Some((title.as_str(), subtitle.as_str())),
            _ => None,
        })
        .expect("a header")
}

fn header_action(entries: &[Entry]) -> &Action {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Header { action, .. } => Some(action),
            _ => None,
        })
        .expect("a header action")
}

fn header_light(entries: &[Entry]) -> Light {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Header { light, .. } => Some(*light),
            _ => None,
        })
        .expect("a header light")
}

fn sections(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Section(title) => Some(title.as_str()),
            _ => None,
        })
        .collect()
}

fn notes(entries: &[Entry]) -> Vec<&str> {
    entries
        .iter()
        .filter_map(|entry| match entry {
            Entry::Note(text) => Some(text.as_str()),
            _ => None,
        })
        .collect()
}

fn assert_fits_width(entries: &[Entry]) {
    for entry in entries {
        match entry {
            Entry::Header {
                title, subtitle, ..
            } => {
                assert!(title.chars().count() <= WIDTH, "{title}");
                assert!(
                    subtitle.chars().count() <= SUBTITLE_WIDTH,
                    "{subtitle} is wider than {SUBTITLE_WIDTH}"
                );
            }
            Entry::Section(title) => {
                assert!(title.chars().count() <= WIDTH, "{title}");
            }
            Entry::Row(row) => {
                assert!(row.label.chars().count() <= WIDTH, "{}", row.label);
                if let Some(value) = &row.value {
                    assert!(value.chars().count() <= WIDTH, "{value}");
                }
                assert_fits_width(&row.submenu);
            }
            Entry::Note(text) => {
                assert!(text.chars().count() <= WIDTH, "{text}");
            }
            Entry::Separator => {}
        }
    }
}

fn action<'a>(entries: &'a [Entry], label: &str) -> (&'a Action, bool) {
    let found = row(entries, label);
    (
        found
            .action
            .unwrap_or_else(|| panic!("no action labelled {label}")),
        found.enabled,
    )
}

#[test]
fn each_scenario_lights_its_state() {
    for (scenario, light) in [
        ("clear", Light::AllClear),
        ("todo", Light::SomethingToDo),
        ("problem", Light::Problem),
        ("unknown", Light::CantTell),
    ] {
        assert_eq!(signals(scenario).light(), light, "{scenario}");
    }
}

#[test]
fn all_clear_menu_lists_every_section_and_value() {
    let menu = menu::build(&signals("clear"), &Settings::default(), now());
    assert_eq!(header(&menu), ("All clear", "Nothing needs attention"));
    assert_eq!(
        sections(&menu),
        ["Checkout", "Update PRs", "Doctor · all 3 pass", "Machine"]
    );
    assert!(matches!(menu[1], Entry::Separator));

    let apply = row(&menu, "Apply…");
    assert_eq!(apply.symbol, Some("apple.terminal"));
    assert!(apply.bold);
    assert_eq!(apply.shortcut, Some('a'));
    assert_eq!(
        apply.action,
        Some(&terminal_action(&Settings::default(), ActionName::Apply))
    );
    assert!(apply.enabled);
    assert!(!has_row_starting(&menu, "Pull and apply…"));

    let diff = row(&menu, "Show diff…");
    assert_eq!(diff.symbol, Some("plus.forwardslash.minus"));
    assert_eq!(diff.shortcut, Some('d'));
    assert_eq!(
        diff.action,
        Some(&terminal_action(&Settings::default(), ActionName::Diff))
    );
    assert!(diff.enabled);

    for (label, value, symbol) in [
        ("Not applied from HEAD", "none", "arrow.triangle.branch"),
        ("Not applied from main", "none", "arrow.triangle.merge"),
        ("Behind GitHub", "up to date", "icloud.and.arrow.down"),
        ("Uncommitted", "0 files", "square.and.pencil"),
        ("Disk free", "111 GiB", "internaldrive"),
        ("/nix store", "21.5G", "cylinder"),
        ("flake.lock", "3 days old", "clock"),
    ] {
        let found = row(&menu, label);
        assert_eq!(found.value, Some(value), "{label}");
        assert_eq!(found.symbol, Some(symbol), "{label}");
        assert_eq!(found.action, Some(&Action::OpenMap), "{label}");
        assert_eq!(found.tone, None, "{label}");
        assert!(found.enabled, "{label}");
        assert!(!found.bold, "{label}");
    }

    let none_open = row(&menu, "None open");
    assert!(!none_open.enabled);
    assert_eq!(none_open.action, None);

    let agents = row(&menu, "Agents");
    assert!(agents.enabled);
    assert_eq!(agents.value, Some("3"));
    assert_eq!(
        agents.symbol,
        Some("chevron.left.forwardslash.chevron.right")
    );
    assert_eq!(agents.action, None);
    assert_eq!(agents.tone, None);
    assert_eq!(
        notes(agents.submenu).len(),
        0,
        "agent rows are rows, not notes"
    );
    let claude = row(agents.submenu, "claude");
    assert_eq!(claude.value, Some("2.1.339 (Claude Code)"));
    assert!(!claude.enabled);
    assert_eq!(row(agents.submenu, "codex").value, Some("0.174.0"));
    assert_eq!(row(agents.submenu, "opencode").value, Some("2.4.5"));

    let run_doctor = row(&menu, "Run doctor…");
    assert_eq!(run_doctor.symbol, Some("waveform.path.ecg"));
    assert_eq!(
        run_doctor.action,
        Some(&terminal_action(&Settings::default(), ActionName::Doctor))
    );
    assert!(run_doctor.enabled);

    let map = row(&menu, "Open Map…");
    assert_eq!(map.symbol, Some("map"));
    assert_eq!(map.shortcut, Some('m'));
    assert_eq!(map.action, Some(&Action::OpenMap));
    assert!(map.enabled);

    let checked = row(&menu, "Checked 5 min ago");
    assert_eq!(checked.symbol, Some("arrow.triangle.2.circlepath"));
    assert!(!checked.enabled);
    assert_eq!(checked.action, None);

    let check = row(&menu, "Check now");
    assert_eq!(check.symbol, Some("arrow.triangle.2.circlepath"));
    assert_eq!(check.shortcut, Some('r'));
    assert_eq!(check.action, Some(&Action::CheckNow));

    let quit = row(&menu, "Quit macbar");
    assert_eq!(quit.symbol, Some("power"));
    assert_eq!(quit.shortcut, Some('q'));
    assert_eq!(quit.action, Some(&Action::Quit));

    assert_fits_width(&menu);
}

#[test]
fn todo_menu_lists_commits_behind_prs_and_findings() {
    let signals = signals("todo");
    assert_eq!(
        signals.summary(),
        "Something to do: 1 doctor warning, 2 commits on HEAD not applied, checkout 1 commit behind GitHub, 4 commits on main not applied, 1 update PR passing"
    );
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(
        header(&menu),
        (
            "Something to do",
            "1 doctor warning · 2 commits on HEAD not applied · +3 more"
        )
    );
    assert_eq!(header_action(&menu), &Action::OpenMap);
    let apply = row(&menu, "Apply 2 commits…");
    assert_eq!(apply.symbol, Some("apple.terminal"));
    assert!(apply.bold);
    assert_eq!(apply.shortcut, Some('a'));
    assert_eq!(
        apply.action,
        Some(&terminal_action(&Settings::default(), ActionName::Apply))
    );

    let pull = row(&menu, "Pull and apply…");
    assert_eq!(pull.symbol, Some("arrow.triangle.pull"));
    assert_eq!(
        pull.action,
        Some(&terminal_action(&Settings::default(), ActionName::Pull))
    );
    assert_eq!(pull.shortcut, None);
    assert!(pull.enabled);

    for (label, value) in [
        ("Not applied from HEAD", "2 commits"),
        ("Not applied from main", "4 commits"),
        ("Behind GitHub", "1 commit"),
        ("Uncommitted", "1 file"),
    ] {
        assert_eq!(row(&menu, label).value, Some(value), "{label}");
    }

    let forty_nine = row_starting(&menu, "#89 Update llm-agents");
    assert!(forty_nine.label.ends_with('…'));
    assert_eq!(forty_nine.value, Some("passing"));
    assert_eq!(forty_nine.symbol, Some("arrow.triangle.pull"));
    assert_eq!(
        forty_nine.action,
        Some(&Action::Open(
            "https://github.com/ranokay/dotfiles/pull/89".to_owned()
        ))
    );
    assert!(forty_nine.enabled);
    let ninety = row_starting(&menu, "#90 Update flake inputs");
    assert_eq!(ninety.label, "#90 Update flake inputs");
    assert_eq!(ninety.value, Some("pending"));
    assert_eq!(
        ninety.action,
        Some(&Action::Open(
            "https://github.com/ranokay/dotfiles/pull/90".to_owned()
        ))
    );

    assert_eq!(sections(&menu)[2], "Doctor · 2 ok, 1 warning");
    let finding = row_starting(&menu, "generations: 34 system generations, budget 30");
    assert_eq!(finding.tone, Some(Tone::Warn));
    assert_eq!(finding.action, None);
    assert!(finding.enabled);
    assert_eq!(
        notes(finding.submenu).join(" "),
        "34 system generations, budget 30; run mac clean --generations"
    );
    let show = row(finding.submenu, "Show in Map…");
    assert_eq!(show.symbol, Some("map"));
    assert_eq!(show.action, Some(&Action::OpenMap));
    assert!(matches!(
        finding.submenu[finding.submenu.len() - 2],
        Entry::Separator
    ));
    assert_fits_width(&menu);
}

#[test]
fn problem_menu_counts_ok_warn_and_fail_and_wraps_details() {
    let signals = signals("problem");
    assert_eq!(signals.summary(), "Problem: 1 doctor failure");
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(header(&menu), ("Problem", "1 doctor failure"));
    assert_eq!(row(&menu, "Apply 2 commits…").shortcut, Some('a'));
    assert!(!has_row_starting(&menu, "Pull and apply…"));
    for (label, value) in [
        ("Not applied from HEAD", "2 commits"),
        ("Not applied from main", "none"),
        ("Behind GitHub", "up to date"),
        ("Uncommitted", "0 files"),
        ("Disk free", "12 GiB"),
    ] {
        assert_eq!(row(&menu, label).value, Some(value), "{label}");
    }
    assert_eq!(sections(&menu)[2], "Doctor · 1 ok, 1 warning, 1 failure");

    let daemon = row_starting(&menu, "nix-daemon:");
    assert_eq!(daemon.label, "nix-daemon: the Nix daemon is not running");
    assert_eq!(daemon.tone, Some(Tone::Bad));
    assert_eq!(notes(daemon.submenu), ["the Nix daemon is not running"]);
    assert_eq!(
        row(daemon.submenu, "Show in Map…").action,
        Some(&Action::OpenMap)
    );

    let taps = row_starting(&menu, "taps:");
    assert!(taps.label.ends_with('…'));
    assert_eq!(taps.label.chars().count(), WIDTH);
    assert_eq!(taps.tone, Some(Tone::Warn));
    let detail = notes(taps.submenu);
    assert!(detail.len() >= 4, "the long detail wraps: {detail:?}");
    let rejoined = detail.join(" ");
    assert!(rejoined.starts_with("/opt/homebrew/Library/Taps links to"));
    assert!(rejoined.ends_with("does not pin"));
    assert_fits_width(&menu);
}

#[test]
fn unknown_menu_keeps_cant_tell_rows_and_unknown_findings() {
    let signals = signals("unknown");
    assert_eq!(
        signals.summary(),
        "Can't tell: mac updates failed, 1 doctor check unknown"
    );
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(
        header(&menu),
        ("Can't tell", "mac updates failed · 1 doctor check unknown")
    );
    let apply = row(&menu, "Apply…");
    assert_eq!(apply.symbol, Some("apple.terminal"));
    assert!(apply.bold);
    assert_eq!(apply.shortcut, Some('a'));
    assert!(!has_row_starting(&menu, "Pull and apply…"));
    for (label, value) in [
        ("Not applied from HEAD", "unknown (no recorded commit)"),
        ("Not applied from main", "unknown (mac updates failed)"),
        ("Behind GitHub", "unknown (mac updates failed)"),
        ("Uncommitted", "0 files"),
    ] {
        assert_eq!(row(&menu, label).value, Some(value), "{label}");
    }

    let updates = row(&menu, "Can't tell");
    assert_eq!(updates.tone, Some(Tone::Unknown));
    assert_eq!(updates.action, None);
    assert!(updates.enabled);
    assert_eq!(
        notes(updates.submenu),
        ["exit 2: mac updates: gh is not signed in"]
    );

    assert_eq!(sections(&menu)[2], "Doctor · 1 ok, 1 unknown");
    let mas = row_starting(&menu, "mas:");
    assert_eq!(
        mas.label,
        "mas: mas list failed: not signed in to the App Store"
    );
    assert_eq!(mas.tone, Some(Tone::Unknown));
    assert_eq!(
        notes(mas.submenu),
        ["mas list failed: not signed in to the App Store"]
    );
    assert_eq!(
        row(mas.submenu, "Show in Map…").action,
        Some(&Action::OpenMap)
    );
    assert!(row(&menu, "Run doctor…").enabled);
    assert_fits_width(&menu);
}

#[test]
fn a_setting_waiting_for_a_login_says_to_log_out() {
    let mut signals = signals_clear();
    let Some(Ok(rows)) = signals.doctor.as_mut() else {
        panic!("the clear fixture reads doctor");
    };
    rows.push(
        serde_json::from_str(
            r#"{ "id": "session", "status": "warn", "detail": "log out and back in to finish: NSGlobalDomain KeyRepeat (mac apply changed them this session)" }"#,
        )
        .expect("session row"),
    );
    assert_eq!(signals.summary(), "Something to do: log out to finish");
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(header(&menu).1, "log out to finish");
    assert_eq!(sections(&menu)[2], "Doctor · 3 ok, 1 warning");
    let session = row_starting(&menu, "session:");
    assert_eq!(session.tone, Some(Tone::Warn));
    assert!(
        notes(session.submenu)
            .join(" ")
            .starts_with("log out and back in to finish:"),
        "its detail follows: {:?}",
        notes(session.submenu)
    );
    rows_with_other_warning(&mut signals);
    assert_eq!(
        signals.summary(),
        "Something to do: log out to finish, 1 doctor warning"
    );
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(header(&menu).1, "log out to finish · 1 doctor warning");
    assert_eq!(sections(&menu)[2], "Doctor · 3 ok, 2 warnings");
    let taps = row(&menu, "taps: drift");
    assert_eq!(taps.tone, Some(Tone::Warn));
    assert_eq!(notes(taps.submenu), ["drift"]);
}

fn rows_with_other_warning(signals: &mut Signals) {
    let Some(Ok(rows)) = signals.doctor.as_mut() else {
        panic!("the clear fixture reads doctor");
    };
    rows.push(
        serde_json::from_str(r#"{ "id": "taps", "status": "warn", "detail": "drift" }"#)
            .expect("taps row"),
    );
}

#[test]
fn a_terminal_action_names_its_command_and_launch() {
    let settings = Settings::default();
    let Action::Terminal { command, launch } = terminal_action(&settings, ActionName::Doctor)
    else {
        panic!("a terminal action starts its launch");
    };
    assert_eq!(command, "mac doctor");
    assert_eq!(launch, open("warp://tab_config/mac_doctor?new_window=true"));
    let Action::Terminal { command, .. } = terminal_action(&settings, ActionName::Pull) else {
        panic!("a terminal action starts its launch");
    };
    assert_eq!(command, "mac apply --pull");
    assert_eq!(terminal_command(ActionName::Apply), "mac apply");
}

#[test]
fn the_menu_offers_settings_and_about_above_quit() {
    let menu = menu::build(&signals("clear"), &Settings::default(), now());
    let settings = row(&menu, "Settings…");
    assert_eq!(settings.symbol, Some("gearshape"));
    assert_eq!(settings.shortcut, Some(','));
    assert_eq!(settings.action, Some(&Action::OpenSettings));
    assert!(settings.enabled);
    let about = row(&menu, "About macbar");
    assert_eq!(about.symbol, Some("info.circle"));
    assert_eq!(about.shortcut, None);
    assert_eq!(about.action, Some(&Action::OpenAbout));
    assert!(about.enabled);
    let labels: Vec<&str> = rows(&menu)
        .map(|row| row.label)
        .filter(|label| {
            *label == "Check now"
                || *label == "Settings…"
                || *label == "About macbar"
                || *label == "Quit macbar"
        })
        .collect();
    assert_eq!(
        labels,
        ["Check now", "Settings…", "About macbar", "Quit macbar"]
    );
    assert_fits_width(&menu);
}

#[test]
fn declared_actions_drive_the_terminal_rows() {
    let mut declared: serde_json::Value =
        serde_json::from_str(include_str!("settings/declared.json")).expect("declared fixture");
    declared["terminals"]["Warp"]["actions"]["apply"] = serde_json::json!({
        "run": [
            "/Applications/Rex.app/Contents/MacOS/rex",
            "run",
            "--",
            "mac",
            "apply",
        ]
    });
    declared["terminals"]["Warp"]["actions"]["doctor"] =
        serde_json::json!({"open": "/Users/me/bin/mac-doctor.command"});
    let declared = Declared::parse(&declared.to_string()).expect("declared");
    let preferences = Preferences::default();
    let custom = Settings::new(declared, preferences).expect("custom settings");
    let menu = menu::build(&signals("clear"), &custom, now());
    assert_eq!(
        row(&menu, "Apply…").action,
        Some(&Action::Terminal {
            command: "mac apply".to_owned(),
            launch: run(&[
                "/Applications/Rex.app/Contents/MacOS/rex",
                "run",
                "--",
                "mac",
                "apply",
            ]),
        })
    );
    assert_eq!(
        row(&menu, "Run doctor…").action,
        Some(&Action::Terminal {
            command: "mac doctor".to_owned(),
            launch: open("/Users/me/bin/mac-doctor.command"),
        })
    );
}

#[test]
fn before_the_first_reading_nothing_can_be_told() {
    let signals = Signals::default();
    assert_eq!(signals.light(), Light::CantTell);
    assert_eq!(
        signals.summary(),
        "Can't tell: status, doctor, updates not read yet"
    );
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_eq!(
        header(&menu),
        ("Can't tell", "status, doctor, updates not read yet")
    );
    for label in [
        "Not applied from HEAD",
        "Not applied from main",
        "Behind GitHub",
        "Uncommitted",
    ] {
        assert_eq!(row(&menu, label).value, Some("not read yet"), "{label}");
    }
    let not_read: Vec<RowRef> = rows(&menu)
        .filter(|row| row.label == "Not read yet")
        .collect();
    assert_eq!(not_read.len(), 2, "Update PRs and Doctor");
    for row in not_read {
        assert!(!row.enabled);
        assert_eq!(row.action, None);
    }
    assert_eq!(row(&menu, "Status").value, Some("not read yet"));
    assert!(row(&menu, "Run doctor…").enabled);
    assert!(!row(&menu, "Not checked yet").enabled);
    assert_eq!(
        sections(&menu),
        ["Checkout", "Update PRs", "Doctor", "Machine"]
    );
    assert_fits_width(&menu);
}

#[test]
fn the_check_line_says_how_long_ago_or_that_a_check_runs() {
    let mut signals = signals("clear");
    for (age, line) in [
        (20, "Checked just now"),
        (60, "Checked 1 min ago"),
        (14 * 60 + 59, "Checked 14 min ago"),
    ] {
        signals.checked_at = Some(now() - Duration::from_secs(age));
        let menu = menu::build(&signals, &Settings::default(), now());
        let checked = row(&menu, line);
        assert!(!checked.enabled, "{line}");
        assert_eq!(checked.action, None, "{line}");
    }
    signals.checking = true;
    let menu = menu::build(&signals, &Settings::default(), now());
    assert!(!row(&menu, "Checking…").enabled);
}

#[test]
fn terminal_actions_open_warp_tab_configs_and_the_map_opens() {
    let settings = Settings::default();
    let menu = menu::build(&signals("clear"), &settings, now());
    for (label, name) in [
        ("Apply…", ActionName::Apply),
        ("Show diff…", ActionName::Diff),
        ("Run doctor…", ActionName::Doctor),
    ] {
        assert_eq!(
            action(&menu, label),
            (&terminal_action(&settings, name), true)
        );
        assert_eq!(
            terminal_action(&settings, name),
            Action::Terminal {
                command: terminal_command(name),
                launch: open(&format!(
                    "warp://tab_config/mac_{}?new_window=true",
                    name.id()
                )),
            }
        );
    }
    assert_eq!(action(&menu, "Open Map…"), (&Action::OpenMap, true));
    assert_eq!(action(&menu, "Check now"), (&Action::CheckNow, true));
    assert_eq!(action(&menu, "Quit macbar"), (&Action::Quit, true));
}

#[test]
fn a_long_error_is_cut_and_its_text_wraps_in_a_submenu() {
    let reason = "exit 2: error: expectations at /Users/ranokay/.config/mac/expected.json \
                  are incomplete; run mac apply https://github.com/ranokay/dotfiles/blob/main/docs/a-very-long-path-that-has-no-spaces-in-it.md";
    let mut signals = signals("todo");
    signals.doctor = Some(Err(Failure {
        subcommand: Subcommand::Doctor,
        reason: reason.to_owned(),
    }));
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_fits_width(&menu);
    assert_eq!(sections(&menu)[2], "Doctor");
    let doctor = row(&menu, "Can't tell");
    assert_eq!(doctor.tone, Some(Tone::Unknown));
    assert_eq!(doctor.action, None);
    assert!(doctor.enabled);
    let text: String = notes(doctor.submenu).concat();
    assert_eq!(text.replace(' ', ""), reason.replace(' ', ""));
    let pr = row_starting(&menu, "#89 ");
    assert!(pr.label.ends_with('…'), "{}", pr.label);
    assert_eq!(pr.value, Some("passing"));
    assert_eq!(pr.label.chars().count(), WIDTH);
}

#[test]
fn a_word_exactly_as_wide_as_the_menu_gets_a_line_of_its_own() {
    let word = "x".repeat(WIDTH);
    let mut signals = signals("clear");
    signals.status = Some(Err(Failure {
        subcommand: Subcommand::Status,
        reason: format!("exit 2: {word} after"),
    }));
    let menu = menu::build(&signals, &Settings::default(), now());
    assert_fits_width(&menu);
    assert_eq!(row(&menu, "Status").value, Some("can't tell"));
    let status = row(&menu, "Status");
    assert_eq!(notes(status.submenu), ["exit 2:", &word, "after"]);
}

#[test]
fn pull_and_apply_is_offered_only_while_the_checkout_is_behind() {
    for scenario in ["clear", "todo", "problem", "unknown"] {
        let menu = menu::build(&signals(scenario), &Settings::default(), now());
        assert_eq!(
            has_row_starting(&menu, "Pull and apply…"),
            scenario == "todo",
            "{scenario}"
        );
    }
    let menu = menu::build(&signals_clear(), &Settings::default(), now());
    assert!(!has_row_starting(&menu, "Pull and apply…"));
}

#[test]
fn a_failing_update_pr_shows_failing() {
    let mut signals = signals_clear();
    signals.updates = Some(Ok(Updates {
        prs: vec![UpdatePr {
            number: 7,
            title: "Fix the flaky test".to_owned(),
            url: "https://github.com/ranokay/dotfiles/pull/7".to_owned(),
            checks: Checks::Failing,
        }],
        commits_behind_main: Some(0),
        checkout_behind_main: Some(0),
    }));
    let menu = menu::build(&signals, &Settings::default(), now());
    let pr = row(&menu, "#7 Fix the flaky test");
    assert_eq!(pr.value, Some("failing"));
    assert_eq!(pr.symbol, Some("arrow.triangle.pull"));
    assert_eq!(
        pr.action,
        Some(&Action::Open(
            "https://github.com/ranokay/dotfiles/pull/7".to_owned()
        ))
    );
    assert_fits_width(&menu);
}

#[test]
fn the_header_opens_the_map() {
    for (scenario, light) in [
        ("clear", Light::AllClear),
        ("todo", Light::SomethingToDo),
        ("problem", Light::Problem),
        ("unknown", Light::CantTell),
    ] {
        let menu = menu::build(&signals(scenario), &Settings::default(), now());
        assert_eq!(header_action(&menu), &Action::OpenMap, "{scenario}");
        assert_eq!(header_light(&menu), light, "{scenario}");
    }
}

#[test]
fn header_reasons_join_whole_and_long_ones_are_shortened() {
    let first = "x".repeat(SUBTITLE_WIDTH + 10);
    let summary = menu::subtitle(&[first.clone(), "second reason".to_owned()]);
    assert_eq!(summary.chars().count(), SUBTITLE_WIDTH);
    assert!(summary.contains('…'));
    assert!(summary.ends_with(" · +1 more"));
    let alone = menu::subtitle(std::slice::from_ref(&first));
    assert_eq!(alone.chars().count(), SUBTITLE_WIDTH);
    assert!(alone.ends_with('…'));
    assert_eq!(
        menu::subtitle(&["one".to_owned(), "two".to_owned()]),
        "one · two"
    );
    assert_eq!(menu::subtitle(&[]), "Nothing needs attention");
    let long = "y".repeat(SUBTITLE_WIDTH - 4);
    let with_more = menu::subtitle(&[long, "next".to_owned()]);
    assert_eq!(with_more.chars().count(), SUBTITLE_WIDTH);
    assert!(with_more.ends_with(" · +1 more"));
    assert!(with_more.contains('…'));
    let three = menu::subtitle(&[
        "one".to_owned(),
        "two".to_owned(),
        "three".to_owned(),
        "four".to_owned(),
    ]);
    assert_eq!(three, "one · two · three · four");
    let some_left = menu::subtitle(&[
        "12345678901234567890".to_owned(),
        "abcdefghijklmnopqrst".to_owned(),
        "klmnopqrstuvwxyz0123".to_owned(),
        "4567890abcdefghijklm".to_owned(),
        "nopqrstuvwxyz12345678".to_owned(),
    ]);
    assert!(some_left.ends_with(" more"), "{some_left}");
    assert!(some_left.chars().count() <= SUBTITLE_WIDTH, "{some_left}");
    let typical = menu::subtitle(&[
        "2 doctor warnings".to_owned(),
        "23 commits on HEAD not applied".to_owned(),
        "4 commits on main not applied".to_owned(),
    ]);
    assert_eq!(
        typical,
        "2 doctor warnings · 23 commits on HEAD not applied · +1 more"
    );
    assert!(typical.chars().count() <= SUBTITLE_WIDTH);
}
