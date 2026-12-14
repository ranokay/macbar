use std::time::SystemTime;

use crate::mac::{Failure, Reading};
use crate::report::{Checks, Updates, Verdict};
use crate::signals::{Signals, count};

/// The most characters any label holds. An `NSMenu` is as wide as its widest
/// item, so one long reading, such as a command's error, would widen the
/// whole menu: a longer line is cut, and its full text wraps in a submenu.
pub const WIDTH: usize = 56;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Info(String),
    Action {
        action: Action,
        label: String,
        enabled: bool,
    },
    Submenu {
        label: String,
        entries: Vec<Entry>,
    },
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Open(String),
    OpenMap,
    CheckNow,
    Quit,
}

impl Action {
    pub fn id(&self) -> String {
        match self {
            Action::Open(url) => format!("open:{url}"),
            Action::OpenMap => "map".to_owned(),
            Action::CheckNow => "check".to_owned(),
            Action::Quit => "quit".to_owned(),
        }
    }

    pub fn from_id(id: &str) -> Option<Action> {
        match id {
            "map" => Some(Action::OpenMap),
            "check" => Some(Action::CheckNow),
            "quit" => Some(Action::Quit),
            _ => id
                .strip_prefix("open:")
                .map(|url| Action::Open(url.to_owned())),
        }
    }
}

pub fn terminal_action(name: &str) -> Action {
    Action::Open(format!("warp://tab_config/mac_{name}?new_window=true"))
}

/// The `mac` command behind a terminal action's URL, so a failed open can say
/// what to run by hand; `None` for any other URL. The `mac_pull` tab runs
/// `mac apply --pull`.
pub fn terminal_command(url: &str) -> Option<String> {
    let rest = url.strip_prefix("warp://tab_config/mac_")?;
    match rest.split('?').next()? {
        "" => None,
        "pull" => Some("mac apply --pull".to_owned()),
        name => Some(format!("mac {name}")),
    }
}

pub fn build(signals: &Signals, now: SystemTime) -> Vec<Entry> {
    let mut menu = vec![
        Entry::Info(signals.light().title().to_owned()),
        Entry::Separator,
    ];
    menu.extend(not_applied(signals));
    menu.push(Entry::Separator);
    menu.extend(update_prs(signals.updates.as_ref()));
    menu.push(Entry::Separator);
    menu.extend(doctor(signals));
    menu.push(Entry::Separator);
    menu.extend(machine(signals));
    menu.push(Entry::Separator);
    menu.extend([
        action(terminal_action("apply"), "Apply…"),
        // Fast-forwards the checkout to GitHub's main first; only useful when
        // the checkout is behind.
        Entry::Action {
            action: terminal_action("pull"),
            label: "Pull and apply…".to_owned(),
            enabled: signals.checkout_behind().is_some_and(|n| n > 0),
        },
        action(terminal_action("diff"), "Show diff…"),
        action(terminal_action("doctor"), "Run doctor…"),
        action(Action::OpenMap, "Open Map…"),
        Entry::Separator,
        Entry::Info(checked(signals, now)),
        action(Action::CheckNow, "Check now"),
        action(Action::Quit, "Quit"),
    ]);
    menu.into_iter().map(fit).collect()
}

/// Holds an entry to `WIDTH`: a long line keeps its start and lists its full
/// text, wrapped, in a submenu; a long action or submenu label is cut.
fn fit(entry: Entry) -> Entry {
    match entry {
        Entry::Info(text) if text.chars().count() > WIDTH => Entry::Submenu {
            label: shorten(&text, WIDTH),
            entries: wrap(&text).into_iter().map(Entry::Info).collect(),
        },
        Entry::Action {
            action,
            label,
            enabled,
        } => Entry::Action {
            action,
            label: shorten(&label, WIDTH),
            enabled,
        },
        Entry::Submenu { label, entries } => Entry::Submenu {
            label: shorten(&label, WIDTH),
            entries: entries.into_iter().map(fit).collect(),
        },
        entry => entry,
    }
}

/// A reading that failed: the line says so, and its submenu gives the reason.
fn cant_tell(name: &str, failure: &Failure) -> Entry {
    Entry::Submenu {
        label: format!("{name}: can't tell"),
        entries: wrap(&failure.reason).into_iter().map(Entry::Info).collect(),
    }
}

fn action(action: Action, label: &str) -> Entry {
    Entry::Action {
        action,
        label: label.to_owned(),
        enabled: true,
    }
}

fn not_applied(signals: &Signals) -> Vec<Entry> {
    let head = match &signals.status {
        None => "not read yet".to_owned(),
        Some(Err(_)) => "unknown (mac status failed)".to_owned(),
        Some(Ok(status)) => match (status.commits_behind_head, &status.revision) {
            (Some(n), _) => commits(n),
            (None, None) => "unknown (no recorded commit)".to_owned(),
            (None, Some(_)) => "unknown (commit not on HEAD)".to_owned(),
        },
    };
    let main = match &signals.updates {
        None => "not read yet".to_owned(),
        Some(Err(_)) => "unknown (mac updates failed)".to_owned(),
        Some(Ok(updates)) => match updates.commits_behind_main {
            Some(n) => commits(n),
            None => "unknown (GitHub can't compare)".to_owned(),
        },
    };
    let checkout = match &signals.updates {
        None => "not read yet".to_owned(),
        Some(Err(_)) => "unknown (mac updates failed)".to_owned(),
        Some(Ok(updates)) => match updates.checkout_behind_main {
            Some(n) => commits(n),
            None => "unknown (GitHub can't compare)".to_owned(),
        },
    };
    vec![
        Entry::Info(format!("Not applied from HEAD: {head}")),
        Entry::Info(format!("Not applied from main: {main}")),
        Entry::Info(format!("Checkout behind GitHub: {checkout}")),
    ]
}

fn commits(n: u64) -> String {
    if n == 0 {
        "none".to_owned()
    } else {
        count(n as usize, "commit", "commits")
    }
}

fn update_prs(updates: Option<&Reading<Updates>>) -> Vec<Entry> {
    match updates {
        None => vec![Entry::Info("Update PRs: not read yet".to_owned())],
        Some(Err(failure)) => vec![cant_tell("Update PRs", failure)],
        Some(Ok(updates)) if updates.prs.is_empty() => {
            vec![Entry::Info("Update PRs: none open".to_owned())]
        }
        Some(Ok(updates)) => {
            let mut entries = vec![Entry::Info("Update PRs:".to_owned())];
            entries.extend(updates.prs.iter().map(|pr| {
                let checks = match pr.checks {
                    Checks::Passing => "passing",
                    Checks::Pending => "pending",
                    Checks::Failing => "failing",
                };
                let number = format!("#{} ", pr.number);
                let checks = format!(" — {checks}");
                let room = WIDTH.saturating_sub(number.chars().count() + checks.chars().count());
                Entry::Action {
                    action: Action::Open(pr.url.clone()),
                    label: format!("{number}{}{checks}", shorten(&pr.title, room)),
                    enabled: true,
                }
            }));
            entries
        }
    }
}

fn doctor(signals: &Signals) -> Vec<Entry> {
    match &signals.doctor {
        None => vec![Entry::Info("Doctor: not read yet".to_owned())],
        Some(Err(failure)) => vec![cant_tell("Doctor", failure)],
        Some(Ok(rows)) => {
            let findings = signals.findings();
            if findings.is_empty() {
                return vec![Entry::Info(format!(
                    "Doctor: all {} pass",
                    count(rows.len(), "check", "checks")
                ))];
            }
            let mut entries = vec![Entry::Info(format!(
                "Doctor: {}",
                count(findings.len(), "finding", "findings")
            ))];
            entries.extend(findings.into_iter().map(|row| Entry::Submenu {
                label: format!("{} {}", verdict(row.status), row.id),
                entries: wrap(&row.detail).into_iter().map(Entry::Info).collect(),
            }));
            entries
        }
    }
}

fn verdict(status: Verdict) -> &'static str {
    match status {
        Verdict::Ok => "ok",
        Verdict::Warn => "warn",
        Verdict::Fail => "fail",
        Verdict::Unknown => "unknown",
    }
}

fn machine(signals: &Signals) -> Vec<Entry> {
    let status = match &signals.status {
        None => return vec![Entry::Info("Status: not read yet".to_owned())],
        Some(Err(failure)) => return vec![cant_tell("Status", failure)],
        Some(Ok(status)) => status,
    };
    let lock = match status.flake_lock_age_days {
        Some(days) => format!("flake.lock: {} old", count(days as usize, "day", "days")),
        None => "flake.lock: age unknown".to_owned(),
    };
    let agents = status
        .agents
        .iter()
        .map(|(name, version)| Entry::Info(format!("{name} {version}")))
        .collect();
    vec![
        Entry::Info(format!("Disk: {} GiB free", status.free_gib)),
        Entry::Info(format!("/nix: {}", status.nix_store)),
        Entry::Info(lock),
        Entry::Info(format!(
            "Uncommitted: {}",
            count(status.dirty_files as usize, "file", "files")
        )),
        Entry::Submenu {
            label: "Agent versions".to_owned(),
            entries: agents,
        },
    ]
}

fn checked(signals: &Signals, now: SystemTime) -> String {
    if signals.checking {
        return "Checking…".to_owned();
    }
    let Some(at) = signals.checked_at else {
        return "Not checked yet".to_owned();
    };
    let minutes = now.duration_since(at).unwrap_or_default().as_secs() / 60;
    match minutes {
        0 => "Checked just now".to_owned(),
        1 => "Checked 1 min ago".to_owned(),
        n => format!("Checked {n} min ago"),
    }
}

fn shorten(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_owned();
    }
    let cut: String = text.chars().take(width.saturating_sub(1)).collect();
    format!("{}…", cut.trim_end())
}

/// Lines of at most `WIDTH` characters, broken between words; a word longer
/// than that, such as a path, is broken inside it.
fn wrap(text: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    let words = text.split_whitespace().flat_map(|word| {
        let chars: Vec<char> = word.chars().collect();
        chars
            .chunks(WIDTH)
            .map(|piece| piece.iter().collect::<String>())
            .collect::<Vec<_>>()
    });
    for word in words {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > WIDTH {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    if lines.is_empty() {
        lines.push("No detail".to_owned());
    }
    lines
}
