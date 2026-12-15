//! The settings contract the dotfiles generate and pass as `--settings <path>`:
//! parsing, validation and defaults. macbar reads the file; it never writes it.
//! The format is documented in `docs/settings.md`.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::menu::ActionName;

mod defaults;
mod labels;

pub const DEFAULT_DECLARED_IN: &str = "modules/home/macbar.nix";
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Settings {
    pub declared_in: RelativePath,
    pub checks: Checks,
    pub notify: Notify,
    pub terminal: NonEmpty,
    pub actions: Actions,
    pub editor: Editor,
    pub icon: IconStyle,
}

impl Settings {
    pub fn parse(text: &str) -> Result<Settings, String> {
        let mut deserializer = serde_json::Deserializer::from_str(text);
        serde_path_to_error::deserialize(&mut deserializer).map_err(|err| {
            if err.path().iter().next().is_none() {
                err.inner().to_string()
            } else {
                format!("{}: {}", err.path(), err.inner())
            }
        })
    }

    pub fn load(path: &Path) -> Result<Settings, String> {
        let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Settings::parse(&text).map_err(|err| format!("{}: {err}", path.display()))
    }
}

/// An absolute path, such as the editor CLI.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "PathBuf")]
pub struct AbsolutePath(PathBuf);

impl AbsolutePath {
    pub fn as_path(&self) -> &Path {
        &self.0
    }

    fn into_path(self) -> PathBuf {
        self.0
    }
}

impl TryFrom<PathBuf> for AbsolutePath {
    type Error = String;

    fn try_from(path: PathBuf) -> Result<Self, String> {
        if !path.is_absolute() {
            return Err(format!("expected an absolute path, got {path:?}"));
        }
        Ok(Self(path))
    }
}

/// A path relative to the dotfiles checkout, with no `..`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "PathBuf")]
pub struct RelativePath(PathBuf);

impl RelativePath {
    pub fn as_path(&self) -> &Path {
        &self.0
    }
}

impl TryFrom<PathBuf> for RelativePath {
    type Error = String;

    fn try_from(path: PathBuf) -> Result<Self, String> {
        let valid = !path.to_string_lossy().trim().is_empty()
            && path.is_relative()
            && !path
                .components()
                .any(|component| matches!(component, Component::ParentDir));
        if !valid {
            return Err(format!(
                "expected a path relative to the checkout, got {path:?}"
            ));
        }
        Ok(Self(path))
    }
}

/// A non-empty display name or open target.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct NonEmpty(String);

impl NonEmpty {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Builds a compile-time default; parsed values go through `TryFrom`.
    fn trusted(value: impl Into<String>) -> Self {
        Self(value.into())
    }
}

impl TryFrom<String> for NonEmpty {
    type Error = String;

    fn try_from(value: String) -> Result<Self, String> {
        (!value.trim().is_empty())
            .then_some(Self(value))
            .ok_or_else(|| "must not be empty".to_owned())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    pub mac_minutes: MacMinutes,
    pub github_minutes: GithubMinutes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u64")]
#[repr(u64)]
pub enum MacMinutes {
    Five = 5,
    #[default]
    Fifteen = 15,
    Thirty = 30,
}

impl MacMinutes {
    pub fn duration(self) -> Duration {
        Duration::from_secs(self as u64 * 60)
    }
}

impl TryFrom<u64> for MacMinutes {
    type Error = String;

    fn try_from(value: u64) -> Result<Self, String> {
        match value {
            5 => Ok(Self::Five),
            15 => Ok(Self::Fifteen),
            30 => Ok(Self::Thirty),
            other => Err(format!("expected 5, 15 or 30, got {other}")),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "u64")]
#[repr(u64)]
pub enum GithubMinutes {
    Fifteen = 15,
    #[default]
    Thirty = 30,
    Sixty = 60,
}

impl GithubMinutes {
    pub fn duration(self) -> Duration {
        Duration::from_secs(self as u64 * 60)
    }
}

impl TryFrom<u64> for GithubMinutes {
    type Error = String;

    fn try_from(value: u64) -> Result<Self, String> {
        match value {
            15 => Ok(Self::Fifteen),
            30 => Ok(Self::Thirty),
            60 => Ok(Self::Sixty),
            other => Err(format!("expected 15, 30 or 60, got {other}")),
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
    #[serde(deserialize_with = "present_quiet_hours")]
    pub quiet_hours: Option<QuietHours>,
}

/// `quiet_hours` is required even though its value may be null; a custom
/// deserializer keeps serde from treating an omitted field as `None`.
fn present_quiet_hours<'de, D>(deserializer: D) -> Result<Option<QuietHours>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Option::<QuietHours>::deserialize(deserializer)
}

impl Notify {
    /// Whether `at` falls inside the configured quiet hours.
    pub fn is_quiet(self, at: TimeOfDay) -> bool {
        self.quiet_hours.is_some_and(|quiet| quiet.contains(at))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClickOpens {
    Map,
    Menu,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(try_from = "String")]
pub struct TimeOfDay {
    minutes: u16,
}

impl TimeOfDay {
    pub const MIDNIGHT: TimeOfDay = TimeOfDay { minutes: 0 };

    pub fn new(hour: u8, minute: u8) -> Option<TimeOfDay> {
        (hour <= 23 && minute <= 59).then(|| TimeOfDay {
            minutes: u16::from(hour) * 60 + u16::from(minute),
        })
    }

    /// Parses exactly `HH:MM` on a 24-hour clock.
    pub fn parse(text: &str) -> Option<TimeOfDay> {
        let bytes = text.as_bytes();
        if bytes.len() != 5 || bytes[2] != b':' {
            return None;
        }
        if ![0, 1, 3, 4].into_iter().all(|i| bytes[i].is_ascii_digit()) {
            return None;
        }
        let hour = (bytes[0] - b'0') * 10 + (bytes[1] - b'0');
        let minute = (bytes[3] - b'0') * 10 + (bytes[4] - b'0');
        TimeOfDay::new(hour, minute)
    }

    pub fn minutes(self) -> u16 {
        self.minutes
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        TimeOfDay::parse(&text)
            .ok_or_else(|| format!("expected HH:MM on a 24-hour clock, got {text:?}"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "QuietHoursSpec")]
pub struct QuietHours {
    pub from: TimeOfDay,
    pub to: TimeOfDay,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct QuietHoursSpec {
    from: TimeOfDay,
    to: TimeOfDay,
}

impl TryFrom<QuietHoursSpec> for QuietHours {
    type Error = String;

    fn try_from(spec: QuietHoursSpec) -> Result<Self, String> {
        if spec.from == spec.to {
            return Err(format!(
                "quiet hours must have different from and to times, got {}",
                spec.from
            ));
        }
        Ok(Self {
            from: spec.from,
            to: spec.to,
        })
    }
}

impl QuietHours {
    /// Whether `time` falls in `[from, to)`. A window whose end is before its
    /// start crosses midnight.
    pub fn contains(self, time: TimeOfDay) -> bool {
        let (from, to, now) = (self.from.minutes(), self.to.minutes(), time.minutes());
        if from < to {
            (from..to).contains(&now)
        } else {
            from > to && (now >= from || now < to)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    Template,
    Colour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EditorKind {
    Vscode,
    Zed,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "PathBuf")]
pub enum EditorCommand {
    /// The default `code` looked up on PATH.
    OnPath(NonEmpty),
    Absolute(AbsolutePath),
}

impl EditorCommand {
    pub fn as_path(&self) -> &Path {
        match self {
            Self::OnPath(value) => Path::new(value.as_str()),
            Self::Absolute(path) => path.as_path(),
        }
    }
}

impl TryFrom<PathBuf> for EditorCommand {
    type Error = String;

    fn try_from(path: PathBuf) -> Result<Self, String> {
        Ok(Self::Absolute(AbsolutePath::try_from(path)?))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Editor {
    pub kind: EditorKind,
    pub command: EditorCommand,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actions {
    pub apply: Launch,
    pub pull: Launch,
    pub diff: Launch,
    pub doctor: Launch,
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

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase", deny_unknown_fields)]
pub enum Launch {
    /// Passed unchanged to `/usr/bin/open`: a URL or a `.command` path.
    Open(NonEmpty),
    /// Spawned directly with no shell: the program and its arguments.
    Run(Argv),
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Argv {
    pub program: PathBuf,
    pub args: Vec<String>,
}

impl TryFrom<Vec<String>> for Argv {
    type Error = String;

    fn try_from(argv: Vec<String>) -> Result<Self, String> {
        let mut argv = argv.into_iter();
        let Some(program) = argv.next() else {
            return Err("must not be empty".to_owned());
        };
        let program = AbsolutePath::try_from(PathBuf::from(program))?.into_path();
        Ok(Argv {
            program,
            args: argv.collect(),
        })
    }
}
