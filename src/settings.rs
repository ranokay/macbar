//! The settings contract the dotfiles generate and pass as `--settings <path>`:
//! parsing, validation and defaults. macbar reads the file; it never writes it.
//! The format is documented in `docs/settings.md`.

use std::fmt;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use serde::de::{self, Deserializer, MapAccess, Visitor};

pub const DEFAULT_DECLARED_IN: &str = "modules/home/macbar.nix";
const WARP_PREFIX: &str = "warp://tab_config/mac_";
const WARP_SUFFIX: &str = "?new_window=true";

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    #[serde(deserialize_with = "de_declared_in")]
    pub declared_in: String,
    pub checks: Checks,
    pub notify: Notify,
    #[serde(deserialize_with = "de_terminal")]
    pub terminal: String,
    pub actions: Actions,
    pub editor: Editor,
    pub icon: IconStyle,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            declared_in: DEFAULT_DECLARED_IN.to_owned(),
            checks: Checks::default(),
            notify: Notify::default(),
            terminal: "Warp".to_owned(),
            actions: Actions::default(),
            editor: Editor {
                kind: EditorKind::Vscode,
                command: PathBuf::from("code"),
            },
            icon: IconStyle::Template,
        }
    }
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, String> {
        serde_json::from_str(text).map_err(|err| err.to_string())
    }

    pub fn load(path: &Path) -> Result<Settings, String> {
        let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Settings::parse(&text).map_err(|err| format!("{}: {err}", path.display()))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    pub mac_minutes: MacMinutes,
    pub github_minutes: GithubMinutes,
}

impl Default for Checks {
    fn default() -> Self {
        Checks {
            mac_minutes: MacMinutes::Fifteen,
            github_minutes: GithubMinutes::Thirty,
        }
    }
}

impl Checks {
    pub fn mac_interval(self) -> Duration {
        self.mac_minutes.duration()
    }

    pub fn github_interval(self) -> Duration {
        self.github_minutes.duration()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MacMinutes {
    Five,
    Fifteen,
    Thirty,
}

impl MacMinutes {
    pub fn minutes(self) -> u64 {
        match self {
            MacMinutes::Five => 5,
            MacMinutes::Fifteen => 15,
            MacMinutes::Thirty => 30,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_secs(self.minutes() * 60)
    }

    pub fn label(self) -> String {
        format!("{} minutes", self.minutes())
    }
}

impl<'de> Deserialize<'de> for MacMinutes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u64::deserialize(deserializer)
            .map_err(|err| de::Error::custom(format!("checks.mac_minutes: {err}")))?;
        match value {
            5 => Ok(MacMinutes::Five),
            15 => Ok(MacMinutes::Fifteen),
            30 => Ok(MacMinutes::Thirty),
            other => Err(de::Error::custom(format!(
                "checks.mac_minutes: expected 5, 15 or 30, got {other}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GithubMinutes {
    Fifteen,
    Thirty,
    Sixty,
}

impl GithubMinutes {
    pub fn minutes(self) -> u64 {
        match self {
            GithubMinutes::Fifteen => 15,
            GithubMinutes::Thirty => 30,
            GithubMinutes::Sixty => 60,
        }
    }

    pub fn duration(self) -> Duration {
        Duration::from_secs(self.minutes() * 60)
    }

    pub fn label(self) -> String {
        match self {
            GithubMinutes::Sixty => "hour".to_owned(),
            other => format!("{} minutes", other.minutes()),
        }
    }
}

impl<'de> Deserialize<'de> for GithubMinutes {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = u64::deserialize(deserializer)
            .map_err(|err| de::Error::custom(format!("checks.github_minutes: {err}")))?;
        match value {
            15 => Ok(GithubMinutes::Fifteen),
            30 => Ok(GithubMinutes::Thirty),
            60 => Ok(GithubMinutes::Sixty),
            other => Err(de::Error::custom(format!(
                "checks.github_minutes: expected 15, 30 or 60, got {other}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notify {
    pub doctor_fails: bool,
    pub doctor_warns: bool,
    pub update_passing: bool,
    pub login_waiting: bool,
    pub click_opens: ClickOpens,
    pub quiet_hours: Option<QuietHours>,
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            doctor_fails: true,
            doctor_warns: false,
            update_passing: false,
            login_waiting: false,
            click_opens: ClickOpens::Map,
            quiet_hours: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClickOpens {
    Map,
    Menu,
}

impl ClickOpens {
    pub fn label(self) -> &'static str {
        match self {
            ClickOpens::Map => "the Map, failing rows first",
            ClickOpens::Menu => "the menu",
        }
    }
}

impl<'de> Deserialize<'de> for ClickOpens {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match string(deserializer, "notify.click_opens")?.as_str() {
            "map" => Ok(ClickOpens::Map),
            "menu" => Ok(ClickOpens::Menu),
            other => Err(de::Error::custom(format!(
                "notify.click_opens: expected \"map\" or \"menu\", got {other:?}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeOfDay {
    minutes: u16,
}

impl TimeOfDay {
    pub const MIDNIGHT: TimeOfDay = TimeOfDay { minutes: 0 };

    pub fn new(hour: u8, minute: u8) -> Option<TimeOfDay> {
        if hour > 23 || minute > 59 {
            return None;
        }
        Some(TimeOfDay {
            minutes: u16::from(hour) * 60 + u16::from(minute),
        })
    }

    /// Parses exactly `HH:MM` on a 24-hour clock.
    pub fn parse(text: &str) -> Option<TimeOfDay> {
        let bytes = text.as_bytes();
        if bytes.len() != 5 || bytes[2] != b':' {
            return None;
        }
        let hour = text[..2].parse().ok()?;
        let minute = text[3..].parse().ok()?;
        TimeOfDay::new(hour, minute)
    }

    pub fn minutes(self) -> u16 {
        self.minutes
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes / 60, self.minutes % 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuietHours {
    pub from: TimeOfDay,
    pub to: TimeOfDay,
}

impl QuietHours {
    /// Whether `time` falls in `[from, to)`. A window whose end is before its
    /// start crosses midnight; equal ends make an empty window.
    pub fn contains(self, time: TimeOfDay) -> bool {
        let from = self.from.minutes();
        let to = self.to.minutes();
        let now = time.minutes();
        if from == to {
            false
        } else if from < to {
            (from..to).contains(&now)
        } else {
            now >= from || now < to
        }
    }
}

impl<'de> Deserialize<'de> for QuietHours {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            #[serde(deserialize_with = "de_quiet_from")]
            from: TimeOfDay,
            #[serde(deserialize_with = "de_quiet_to")]
            to: TimeOfDay,
        }
        let raw = Raw::deserialize(deserializer)
            .map_err(|err| de::Error::custom(format!("notify.quiet_hours: {err}")))?;
        Ok(QuietHours {
            from: raw.from,
            to: raw.to,
        })
    }
}

fn de_quiet_from<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TimeOfDay, D::Error> {
    let text = string(deserializer, "notify.quiet_hours.from")?;
    TimeOfDay::parse(&text).ok_or_else(|| {
        de::Error::custom(format!(
            "notify.quiet_hours.from: expected HH:MM on a 24-hour clock, got {text:?}"
        ))
    })
}

fn de_quiet_to<'de, D: Deserializer<'de>>(deserializer: D) -> Result<TimeOfDay, D::Error> {
    let text = string(deserializer, "notify.quiet_hours.to")?;
    TimeOfDay::parse(&text).ok_or_else(|| {
        de::Error::custom(format!(
            "notify.quiet_hours.to: expected HH:MM on a 24-hour clock, got {text:?}"
        ))
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconStyle {
    Template,
    Colour,
}

impl IconStyle {
    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Template => "Ring (template)",
            IconStyle::Colour => "Ring, coloured by state",
        }
    }
}

impl<'de> Deserialize<'de> for IconStyle {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        match string(deserializer, "icon")?.as_str() {
            "template" => Ok(IconStyle::Template),
            "colour" => Ok(IconStyle::Colour),
            other => Err(de::Error::custom(format!(
                "icon: expected \"template\" or \"colour\", got {other:?}"
            ))),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorKind {
    Vscode,
    Zed,
}

impl EditorKind {
    pub fn label(self) -> &'static str {
        match self {
            EditorKind::Vscode => "VS Code",
            EditorKind::Zed => "Zed",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Editor {
    pub kind: EditorKind,
    pub command: PathBuf,
}

impl Editor {
    pub fn program(&self) -> &Path {
        &self.command
    }

    /// How an error from the editor names the CLI: "VS Code's code" or "Zed".
    pub fn label_command(&self) -> String {
        match self.kind {
            EditorKind::Vscode => "VS Code's code".to_owned(),
            EditorKind::Zed => "Zed".to_owned(),
        }
    }
}

impl<'de> Deserialize<'de> for Editor {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Raw {
            #[serde(deserialize_with = "de_editor_kind")]
            kind: EditorKind,
            #[serde(deserialize_with = "de_editor_command")]
            command: PathBuf,
        }
        let raw = Raw::deserialize(deserializer)?;
        Ok(Editor {
            kind: raw.kind,
            command: raw.command,
        })
    }
}

fn de_editor_kind<'de, D: Deserializer<'de>>(deserializer: D) -> Result<EditorKind, D::Error> {
    match string(deserializer, "editor.kind")?.as_str() {
        "vscode" => Ok(EditorKind::Vscode),
        "zed" => Ok(EditorKind::Zed),
        other => Err(de::Error::custom(format!(
            "editor.kind: expected \"vscode\" or \"zed\", got {other:?}"
        ))),
    }
}

fn de_editor_command<'de, D: Deserializer<'de>>(deserializer: D) -> Result<PathBuf, D::Error> {
    let path = PathBuf::deserialize(deserializer)
        .map_err(|err| de::Error::custom(format!("editor.command: {err}")))?;
    if !path.is_absolute() {
        return Err(de::Error::custom(format!(
            "editor.command: expected an absolute path, got {:?}",
            path
        )));
    }
    Ok(path)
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actions {
    #[serde(deserialize_with = "de_apply")]
    pub apply: Launch,
    #[serde(deserialize_with = "de_pull")]
    pub pull: Launch,
    #[serde(deserialize_with = "de_diff")]
    pub diff: Launch,
    #[serde(deserialize_with = "de_doctor")]
    pub doctor: Launch,
}

impl Default for Actions {
    fn default() -> Self {
        Actions {
            apply: Launch::warp("apply"),
            pull: Launch::warp("pull"),
            diff: Launch::warp("diff"),
            doctor: Launch::warp("doctor"),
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

fn de_apply<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Launch, D::Error> {
    Launch::deserialize_named(deserializer, "actions.apply")
}

fn de_pull<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Launch, D::Error> {
    Launch::deserialize_named(deserializer, "actions.pull")
}

fn de_diff<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Launch, D::Error> {
    Launch::deserialize_named(deserializer, "actions.diff")
}

fn de_doctor<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Launch, D::Error> {
    Launch::deserialize_named(deserializer, "actions.doctor")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Launch {
    /// Passed unchanged to `/usr/bin/open`: a URL or a `.command` path.
    Open(String),
    /// Spawned directly with no shell: the program and its arguments.
    Run(Vec<String>),
}

impl Launch {
    fn warp(name: &str) -> Launch {
        Launch::Open(format!("{WARP_PREFIX}{name}{WARP_SUFFIX}"))
    }

    /// Splits a `run` argv into its program and arguments.
    pub fn command_parts(&self) -> Option<(&str, &[String])> {
        match self {
            Launch::Open(_) => None,
            Launch::Run(argv) => {
                let (program, args) = argv.split_first()?;
                Some((program.as_str(), args))
            }
        }
    }

    /// How the Settings window describes the launch, after the `mac` command.
    pub fn describe(&self) -> String {
        match self {
            Launch::Open(target) => format!("opens {target}"),
            Launch::Run(argv) => {
                let words: Vec<String> = argv.iter().map(|arg| quoted(arg)).collect();
                format!("runs {}", words.join(" "))
            }
        }
    }

    fn deserialize_named<'de, D: Deserializer<'de>>(
        deserializer: D,
        field: &'static str,
    ) -> Result<Self, D::Error> {
        struct LaunchVisitor(&'static str);

        impl<'de> Visitor<'de> for LaunchVisitor {
            type Value = Launch;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(
                    f,
                    "{}: expected an object with exactly one of open or run",
                    self.0
                )
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Launch, A::Error> {
                let mut open: Option<String> = None;
                let mut run: Option<Vec<String>> = None;
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "open" if open.is_none() => {
                            open = Some(map.next_value().map_err(|err| {
                                de::Error::custom(format!("{}.open: {err}", self.0))
                            })?);
                        }
                        "run" if run.is_none() => {
                            run = Some(map.next_value().map_err(|err| {
                                de::Error::custom(format!("{}.run: {err}", self.0))
                            })?);
                        }
                        "open" | "run" => {
                            return Err(de::Error::custom(format!(
                                "{}: duplicate field `{key}`",
                                self.0
                            )));
                        }
                        other => {
                            return Err(de::Error::custom(format!(
                                "{}: unknown field `{other}`, expected `open` or `run`",
                                self.0
                            )));
                        }
                    }
                }
                match (open, run) {
                    (Some(target), None) => {
                        if target.trim().is_empty() {
                            return Err(de::Error::custom(format!(
                                "{}.open: must not be empty",
                                self.0
                            )));
                        }
                        Ok(Launch::Open(target))
                    }
                    (None, Some(argv)) => {
                        let Some(program) = argv.first() else {
                            return Err(de::Error::custom(format!(
                                "{}.run: must not be empty",
                                self.0
                            )));
                        };
                        if !Path::new(program).is_absolute() {
                            return Err(de::Error::custom(format!(
                                "{}.run: program {program:?} must be an absolute path",
                                self.0
                            )));
                        }
                        Ok(Launch::Run(argv))
                    }
                    (Some(_), Some(_)) => Err(de::Error::custom(format!(
                        "{}: expected exactly one of open or run, got both",
                        self.0
                    ))),
                    (None, None) => Err(de::Error::custom(format!(
                        "{}: expected one of open or run, got neither",
                        self.0
                    ))),
                }
            }
        }

        deserializer.deserialize_map(LaunchVisitor(field))
    }
}

fn quoted(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@%+=,".contains(c));
    if plain {
        arg.to_owned()
    } else {
        format!("{arg:?}")
    }
}

fn string<'de, D: Deserializer<'de>>(deserializer: D, field: &str) -> Result<String, D::Error> {
    String::deserialize(deserializer).map_err(|err| de::Error::custom(format!("{field}: {err}")))
}

fn de_terminal<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = string(deserializer, "terminal")?;
    if value.trim().is_empty() {
        return Err(de::Error::custom("terminal: must not be empty"));
    }
    Ok(value)
}

fn de_declared_in<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let value = string(deserializer, "declared_in")?;
    let path = Path::new(&value);
    let relative = !value.trim().is_empty()
        && path.is_relative()
        && !path
            .components()
            .any(|component| matches!(component, Component::ParentDir));
    if !relative {
        return Err(de::Error::custom(format!(
            "declared_in: expected a path relative to the checkout, got {value:?}"
        )));
    }
    Ok(value)
}
