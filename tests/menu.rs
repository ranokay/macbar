use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use macbar::mac::{Subcommand, interpret};
use macbar::menu::{self, Action, Entry, terminal_action};
use macbar::signals::{Light, Signals};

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

fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
}

fn labels(entries: &[Entry]) -> Vec<String> {
    entries
        .iter()
        .flat_map(|entry| match entry {
            Entry::Info(label) | Entry::Action { label, .. } => vec![label.clone()],
            Entry::Submenu { label, entries } => {
                let mut all = vec![label.clone()];
                all.extend(
                    labels(entries)
                        .into_iter()
                        .map(|inner| format!("  {inner}")),
                );
                all
            }
            Entry::Separator => vec!["—".to_owned()],
        })
        .collect()
}

fn action<'a>(entries: &'a [Entry], label: &str) -> (&'a Action, bool) {
    entries
        .iter()
        .find_map(|entry| match entry {
            Entry::Action {
                action,
                label: found,
                enabled,
            } if found == label => Some((action, *enabled)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no action labelled {label}"))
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
fn all_clear_menu_lists_every_signal() {
    let menu = menu::build(&signals("clear"), now());
    assert_eq!(
        labels(&menu),
        [
            "All clear",
            "—",
            "Not applied from HEAD: none",
            "Not applied from main: none",
            "—",
            "Update PRs: none open",
            "—",
            "Doctor: all 3 checks pass",
            "—",
            "Disk: 111 GiB free",
            "/nix: 21.5G",
            "flake.lock: 3 days old",
            "Uncommitted: 0 files",
            "Agent versions",
            "  claude 2.1.339 (Claude Code)",
            "  codex 0.174.0",
            "  opencode 2.4.5",
            "—",
            "Apply…",
            "Show diff…",
            "Run doctor…",
            "Open Map…",
            "—",
            "Checked 5 min ago",
            "Check now",
            "Quit",
        ]
    );
}

#[test]
fn commits_not_applied_and_a_passing_update_pr_are_something_to_do() {
    let signals = signals("todo");
    assert_eq!(
        signals.summary(),
        "Something to do: 2 commits on HEAD not applied, 4 commits on main not applied, 1 update PR passing"
    );
    let menu = menu::build(&signals, now());
    let labels = labels(&menu);
    assert_eq!(labels[0], "Something to do");
    assert!(labels.contains(&"Not applied from HEAD: 2 commits".to_owned()));
    assert!(labels.contains(&"Not applied from main: 4 commits".to_owned()));
    let (pr, enabled) = action(
        &menu,
        "#89 Update llm-agents and the pinned mise, hk and Periphery Pro… — passing",
    );
    assert_eq!(
        pr,
        &Action::Open("https://github.com/ranokay/dotfiles/pull/89".to_owned())
    );
    assert!(enabled);
    action(&menu, "#90 Update flake inputs — pending");
}

#[test]
fn a_doctor_warning_or_low_disk_is_a_problem_before_anything_to_do() {
    let signals = signals("problem");
    assert_eq!(signals.summary(), "Problem: 1 doctor finding, 12 GiB free");
    let labels = labels(&menu::build(&signals, now()));
    assert_eq!(labels[0], "Problem");
    let at = labels
        .iter()
        .position(|label| label == "Doctor: 1 finding")
        .expect("findings header");
    assert_eq!(
        labels[at + 1..at + 5],
        [
            "warn taps",
            "  /opt/homebrew/Library/Taps links to",
            "  /nix/store/0f1x4ccbq9yrv3jxbpfrcqzv5s0x9n6c-taps instead of the store",
            "  path the setup script names, so brew may read taps that the",
        ]
    );
    assert!(labels.contains(&"Disk: 12 GiB free".to_owned()));
}

#[test]
fn a_failed_command_or_an_unknown_doctor_row_is_cant_tell() {
    let signals = signals("unknown");
    assert_eq!(
        signals.summary(),
        "Can't tell: mac updates failed, 1 doctor check unknown"
    );
    let labels = labels(&menu::build(&signals, now()));
    assert_eq!(labels[0], "Can't tell");
    assert!(
        labels.contains(
            &"Update PRs: can't tell (exit 2: mac updates: gh is not signed in)".to_owned()
        )
    );
    assert!(labels.contains(&"Not applied from HEAD: unknown (no recorded commit)".to_owned()));
    assert!(labels.contains(&"Not applied from main: unknown (mac updates failed)".to_owned()));
    assert!(labels.contains(&"unknown mas".to_owned()));
}

#[test]
fn before_the_first_reading_nothing_can_be_told() {
    let signals = Signals::default();
    assert_eq!(signals.light(), Light::CantTell);
    assert_eq!(
        signals.summary(),
        "Can't tell: status, doctor, updates not read yet"
    );
    let labels = labels(&menu::build(&signals, now()));
    assert!(labels.contains(&"Not checked yet".to_owned()));
    assert!(labels.contains(&"Update PRs: not read yet".to_owned()));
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
        assert!(labels(&menu::build(&signals, now())).contains(&line.to_owned()));
    }
    signals.checking = true;
    assert!(labels(&menu::build(&signals, now())).contains(&"Checking…".to_owned()));
}

#[test]
fn terminal_actions_open_warp_tab_configs_and_the_map_waits_for_v0_2() {
    let menu = menu::build(&signals("clear"), now());
    for (label, name) in [
        ("Apply…", "apply"),
        ("Show diff…", "diff"),
        ("Run doctor…", "doctor"),
    ] {
        assert_eq!(action(&menu, label), (&terminal_action(name), true));
        assert_eq!(
            terminal_action(name),
            Action::Open(format!("warp://tab_config/mac_{name}?new_window=true"))
        );
    }
    assert_eq!(action(&menu, "Open Map…"), (&Action::OpenMap, false));
    assert_eq!(action(&menu, "Check now"), (&Action::CheckNow, true));
    assert_eq!(action(&menu, "Quit"), (&Action::Quit, true));
}

#[test]
fn a_picked_menu_id_names_its_action() {
    for action in [
        Action::Open("https://github.com/ranokay/dotfiles/pull/89".to_owned()),
        terminal_action("apply"),
        Action::OpenMap,
        Action::CheckNow,
        Action::Quit,
    ] {
        assert_eq!(Action::from_id(&action.id()), Some(action));
    }
    assert_eq!(Action::from_id("info.3"), None);
}
