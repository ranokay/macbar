use std::time::SystemTime;

use crate::mac::{Failure, Reading};
use crate::report::{Checks, DoctorRow, Verdict};
use crate::settings::{Actions, Launch, Settings};
use crate::signals::{Light, Signals, VerdictCounts, count};

/// The most characters any label holds. An `NSMenu` is as wide as its widest
/// item, so one long reading, such as a command's error, would widen the
/// whole menu: a longer line is cut, and its full text wraps in a submenu.
pub const WIDTH: usize = 56;

/// The 13 pt `WIDTH` scaled to the ~11 pt subtitle font.
pub const SUBTITLE_WIDTH: usize = 66;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Good,
    Warn,
    Bad,
    Unknown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    pub label: String,
    pub symbol: Option<&'static str>,
    pub tone: Option<Tone>,
    pub value: Option<String>,
    pub action: Option<Action>,
    pub shortcut: Option<char>,
    pub bold: bool,
    pub enabled: bool,
    pub submenu: Vec<Entry>,
}

impl Row {
    fn value(label: &str, value: String) -> Self {
        Self {
            label: label.to_owned(),
            value: Some(value),
            ..Self::default()
        }
    }

    fn action(symbol: &'static str, label: &str, action: Action, shortcut: Option<char>) -> Self {
        Self {
            label: label.to_owned(),
            symbol: Some(symbol),
            action: Some(action),
            shortcut,
            enabled: true,
            ..Self::default()
        }
    }

    fn read_only(label: &str, symbol: &'static str, value: String) -> Self {
        Self {
            label: label.to_owned(),
            symbol: Some(symbol),
            value: Some(value),
            action: Some(Action::OpenMap),
            enabled: true,
            ..Self::default()
        }
    }

    fn disabled(label: &str) -> Self {
        Self {
            label: label.to_owned(),
            ..Self::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Header {
        title: String,
        subtitle: String,
        action: Action,
        light: Light,
    },
    Section(String),
    Row(Row),
    Note(String),
    Separator,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Open(String),
    /// A terminal action: the `mac` command it runs and how it starts.
    Terminal {
        command: String,
        launch: Launch,
    },
    OpenMap,
    OpenSettings,
    OpenAbout,
    CheckNow,
    Quit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActionName {
    Apply,
    Pull,
    Diff,
    Doctor,
}

impl ActionName {
    pub const ALL: [ActionName; 4] = [
        ActionName::Apply,
        ActionName::Pull,
        ActionName::Diff,
        ActionName::Doctor,
    ];

    pub fn id(self) -> &'static str {
        match self {
            ActionName::Apply => "apply",
            ActionName::Pull => "pull",
            ActionName::Diff => "diff",
            ActionName::Doctor => "doctor",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            ActionName::Apply => "Apply runs",
            ActionName::Pull => "Pull and apply runs",
            ActionName::Diff => "Show diff runs",
            ActionName::Doctor => "Doctor runs",
        }
    }
}

impl Actions {
    pub fn get(&self, name: ActionName) -> &Launch {
        match name {
            ActionName::Apply => &self.apply,
            ActionName::Pull => &self.pull,
            ActionName::Diff => &self.diff,
            ActionName::Doctor => &self.doctor,
        }
    }
}

/// The `mac` command behind a terminal action, so a failed start can say what
/// to run by hand. The pull action fast-forwards before applying.
pub fn terminal_command(name: ActionName) -> String {
    match name {
        ActionName::Pull => "mac apply --pull".to_owned(),
        other => format!("mac {}", other.id()),
    }
}

pub fn terminal_action(settings: &Settings, name: ActionName) -> Action {
    Action::Terminal {
        command: terminal_command(name),
        launch: settings.actions.get(name).clone(),
    }
}

pub fn build(signals: &Signals, settings: &Settings, now: SystemTime) -> Vec<Entry> {
    let mut menu = vec![header(signals), Entry::Separator];
    menu.extend(action_rows(signals, settings));
    menu.extend(checkout(signals));
    menu.extend(update_prs(signals));
    menu.extend(doctor(signals, settings));
    menu.extend(machine(signals));
    menu.extend([
        Entry::Row(Row::action("map", "Open Map…", Action::OpenMap, Some('m'))),
        Entry::Separator,
        Entry::Row(Row {
            symbol: Some("arrow.triangle.2.circlepath"),
            ..Row::disabled(&checked(signals, now))
        }),
        Entry::Row(Row::action(
            "arrow.triangle.2.circlepath",
            "Check now",
            Action::CheckNow,
            Some('r'),
        )),
        Entry::Row(Row::action(
            "gearshape",
            "Settings…",
            Action::OpenSettings,
            Some(','),
        )),
        Entry::Row(Row::action(
            "info.circle",
            "About macbar",
            Action::OpenAbout,
            None,
        )),
        Entry::Row(Row::action("power", "Quit macbar", Action::Quit, Some('q'))),
    ]);
    menu.into_iter().map(fit).collect()
}

fn header(signals: &Signals) -> Entry {
    let light = signals.light();
    Entry::Header {
        title: light.title().to_owned(),
        subtitle: subtitle(&signals.reasons()),
        action: Action::OpenMap,
        light,
    }
}

fn more(remaining: usize) -> String {
    if remaining == 0 {
        String::new()
    } else {
        format!(" · +{remaining} more")
    }
}

pub fn subtitle(reasons: &[String]) -> String {
    let mut subtitle = String::new();
    let mut used = 0;
    for (index, reason) in reasons.iter().enumerate() {
        let remaining = reasons.len() - index - 1;
        let suffix = more(remaining);
        let separator = if used == 0 { "" } else { " · " };
        let needed = subtitle.chars().count()
            + separator.chars().count()
            + reason.chars().count()
            + suffix.chars().count();
        if needed <= SUBTITLE_WIDTH {
            subtitle.push_str(separator);
            subtitle.push_str(reason);
            used = index + 1;
        } else if used == 0 {
            let width = SUBTITLE_WIDTH.saturating_sub(suffix.chars().count());
            let mut summary = shorten(reason, width);
            summary.push_str(&suffix);
            return summary;
        } else {
            break;
        }
    }
    if used < reasons.len() {
        subtitle.push_str(&more(reasons.len() - used));
    }
    if subtitle.is_empty() {
        "Nothing needs attention".to_owned()
    } else {
        subtitle
    }
}

fn action_rows(signals: &Signals, settings: &Settings) -> Vec<Entry> {
    let apply = match &signals.status {
        Some(Ok(status)) => status
            .commits_behind_head
            .filter(|n| *n > 0)
            .map(|n| format!("Apply {}…", count(n as usize, "commit", "commits"))),
        _ => None,
    };
    let mut apply_row = Row::action(
        "apple.terminal",
        apply.as_deref().unwrap_or("Apply…"),
        terminal_action(settings, ActionName::Apply),
        Some('a'),
    );
    apply_row.bold = true;
    let mut rows = vec![Entry::Row(apply_row)];
    // Fast-forwards the checkout to GitHub's main first; only offered when
    // the checkout is behind.
    if signals.checkout_behind().is_some_and(|n| n > 0) {
        rows.push(Entry::Row(Row::action(
            "arrow.triangle.pull",
            "Pull and apply…",
            terminal_action(settings, ActionName::Pull),
            None,
        )));
    }
    rows.push(Entry::Row(Row::action(
        "plus.forwardslash.minus",
        "Show diff…",
        terminal_action(settings, ActionName::Diff),
        Some('d'),
    )));
    rows
}

fn reading<T>(
    reading: &Option<Reading<T>>,
    failed: &str,
    value: impl FnOnce(&T) -> String,
) -> String {
    match reading {
        None => "not read yet".to_owned(),
        Some(Err(_)) => format!("unknown ({failed})"),
        Some(Ok(reading)) => value(reading),
    }
}

fn checkout(signals: &Signals) -> Vec<Entry> {
    let head = reading(&signals.status, "mac status failed", |status| {
        match (status.commits_behind_head, &status.revision) {
            (Some(n), _) => commits(n),
            (None, None) => "unknown (no recorded commit)".to_owned(),
            (None, Some(_)) => "unknown (commit not on HEAD)".to_owned(),
        }
    });
    let main = reading(
        &signals.updates,
        "mac updates failed",
        |updates| match updates.commits_behind_main {
            Some(n) => commits(n),
            None => "unknown (GitHub can't compare)".to_owned(),
        },
    );
    let behind = reading(
        &signals.updates,
        "mac updates failed",
        |updates| match updates.checkout_behind_main {
            Some(0) => "up to date".to_owned(),
            Some(n) => count(n as usize, "commit", "commits"),
            None => "unknown (GitHub can't compare)".to_owned(),
        },
    );
    let uncommitted = reading(&signals.status, "mac status failed", |status| {
        count(status.dirty_files as usize, "file", "files")
    });
    vec![
        Entry::Section("Checkout".to_owned()),
        Entry::Row(Row::read_only(
            "Not applied from HEAD",
            "arrow.triangle.branch",
            head,
        )),
        Entry::Row(Row::read_only(
            "Not applied from main",
            "arrow.triangle.merge",
            main,
        )),
        Entry::Row(Row::read_only(
            "Behind GitHub",
            "icloud.and.arrow.down",
            behind,
        )),
        Entry::Row(Row::read_only(
            "Uncommitted",
            "square.and.pencil",
            uncommitted,
        )),
    ]
}

fn commits(n: u64) -> String {
    if n == 0 {
        "none".to_owned()
    } else {
        count(n as usize, "commit", "commits")
    }
}

fn update_prs(signals: &Signals) -> Vec<Entry> {
    let mut entries = vec![Entry::Section("Update PRs".to_owned())];
    match &signals.updates {
        None => entries.push(Entry::Row(Row::disabled("Not read yet"))),
        Some(Err(failure)) => entries.push(Entry::Row(cant_tell_row("Can't tell", failure))),
        Some(Ok(updates)) if updates.prs.is_empty() => {
            entries.push(Entry::Row(Row::disabled("None open")));
        }
        Some(Ok(updates)) => {
            entries.extend(updates.prs.iter().map(|pr| {
                let value = match pr.checks {
                    Checks::Passing => "passing",
                    Checks::Pending => "pending",
                    Checks::Failing => "failing",
                };
                Entry::Row(Row {
                    label: format!("#{} {}", pr.number, pr.title),
                    symbol: Some("arrow.triangle.pull"),
                    value: Some(value.to_owned()),
                    action: Some(Action::Open(pr.url.clone())),
                    enabled: true,
                    ..Row::default()
                })
            }));
        }
    }
    entries
}

fn doctor(signals: &Signals, settings: &Settings) -> Vec<Entry> {
    let (title, status_entries) = match &signals.doctor {
        None => (
            "Doctor".to_owned(),
            vec![Entry::Row(Row::disabled("Not read yet"))],
        ),
        Some(Err(failure)) => (
            "Doctor".to_owned(),
            vec![Entry::Row(cant_tell_row("Can't tell", failure))],
        ),
        Some(Ok(_)) => {
            let counts = signals.verdict_counts();
            let findings = signals.findings();
            let title = doctor_title(counts);
            let entries = findings.into_iter().map(finding_row).collect();
            (title, entries)
        }
    };
    let mut entries = vec![Entry::Section(title)];
    entries.extend(status_entries);
    entries.push(Entry::Row(Row::action(
        "waveform.path.ecg",
        "Run doctor…",
        terminal_action(settings, ActionName::Doctor),
        None,
    )));
    entries
}

fn doctor_title(counts: VerdictCounts) -> String {
    let total = counts.ok + counts.warn + counts.fail + counts.unknown;
    if counts.warn == 0 && counts.fail == 0 && counts.unknown == 0 {
        return format!("Doctor · all {total} pass");
    }
    let mut parts = Vec::new();
    if counts.ok > 0 {
        parts.push(format!("{} ok", counts.ok));
    }
    if counts.warn > 0 {
        parts.push(count(counts.warn, "warning", "warnings"));
    }
    if counts.fail > 0 {
        parts.push(count(counts.fail, "failure", "failures"));
    }
    if counts.unknown > 0 {
        parts.push(format!("{} unknown", counts.unknown));
    }
    format!("Doctor · {}", parts.join(", "))
}

fn finding_row(row: &DoctorRow) -> Entry {
    let tone = match row.status {
        Verdict::Ok => Tone::Good,
        Verdict::Warn => Tone::Warn,
        Verdict::Fail => Tone::Bad,
        Verdict::Unknown => Tone::Unknown,
    };
    let short = row.detail.split(';').next().unwrap_or_default().trim();
    let label = if short.is_empty() {
        row.id.clone()
    } else {
        format!("{}: {short}", row.id)
    };
    let mut submenu: Vec<Entry> = wrap(&row.detail).into_iter().map(Entry::Note).collect();
    submenu.push(Entry::Separator);
    submenu.push(Entry::Row(Row::action(
        "map",
        "Show in Map…",
        Action::OpenMap,
        None,
    )));
    Entry::Row(Row {
        label,
        tone: Some(tone),
        enabled: true,
        submenu,
        ..Row::default()
    })
}

fn machine(signals: &Signals) -> Vec<Entry> {
    let mut entries = vec![Entry::Section("Machine".to_owned())];
    match &signals.status {
        None => entries.push(Entry::Row(Row::value("Status", "not read yet".to_owned()))),
        Some(Err(failure)) => entries.push(Entry::Row(Row {
            value: Some("can't tell".to_owned()),
            ..cant_tell_row("Status", failure)
        })),
        Some(Ok(status)) => {
            entries.push(Entry::Row(Row::read_only(
                "Disk free",
                "internaldrive",
                format!("{} GiB", status.free_gib),
            )));
            entries.push(Entry::Row(Row::read_only(
                "/nix store",
                "cylinder",
                status.nix_store.clone(),
            )));
            let lock = match status.flake_lock_age_days {
                Some(days) => format!("{} old", count(days as usize, "day", "days")),
                None => "age unknown".to_owned(),
            };
            entries.push(Entry::Row(Row::read_only("flake.lock", "clock", lock)));
            let agents = status
                .agents
                .iter()
                .map(|(name, version)| Entry::Row(Row::value(name, version.clone())))
                .collect();
            entries.push(Entry::Row(Row {
                label: "Agents".to_owned(),
                symbol: Some("chevron.left.forwardslash.chevron.right"),
                value: Some(status.agents.len().to_string()),
                enabled: true,
                submenu: agents,
                ..Row::default()
            }));
        }
    }
    entries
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

fn cant_tell_row(label: &str, failure: &Failure) -> Row {
    Row {
        label: label.to_owned(),
        tone: Some(Tone::Unknown),
        enabled: true,
        submenu: notes(&failure.reason),
        ..Row::default()
    }
}

fn notes(text: &str) -> Vec<Entry> {
    wrap(text).into_iter().map(Entry::Note).collect()
}

fn fit(entry: Entry) -> Entry {
    match entry {
        Entry::Header {
            title,
            subtitle,
            action,
            light,
        } => Entry::Header {
            title: shorten(&title, WIDTH),
            subtitle,
            action,
            light,
        },
        Entry::Section(title) => Entry::Section(shorten(&title, WIDTH)),
        Entry::Row(mut row) => {
            row.label = shorten(&row.label, WIDTH);
            row.value = row.value.map(|value| shorten(&value, WIDTH));
            row.submenu = row.submenu.into_iter().map(fit).collect();
            Entry::Row(row)
        }
        Entry::Note(text) => Entry::Note(shorten(&text, WIDTH)),
        Entry::Separator => Entry::Separator,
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
