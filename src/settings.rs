//! The settings contract the dotfiles generate and pass as `--settings <path>`:
//! parsing, validation and defaults. macbar reads the file; it never writes it.
//! The format is documented in `docs/settings.md`.

use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

mod defaults;
mod display;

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
            let path = err.path().to_string();
            if path.is_empty() {
                err.inner().to_string()
            } else {
                format!("{path}: {}", err.inner())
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

    fn unvalidated(path: impl Into<PathBuf>) -> Self {
        Self(path.into())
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

impl Checks {
    pub fn mac_interval(self) -> Duration {
        self.mac_minutes.duration()
    }

    pub fn github_interval(self) -> Duration {
        self.github_minutes.duration()
    }
}

macro_rules! minutes_enum {
    ($name:ident, $default:ident, [$($value:literal => $variant:ident),+ $(,)?], $expected:literal) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
        #[serde(try_from = "u64")]
        pub enum $name {
            $($variant),+
        }

        impl Default for $name {
            fn default() -> Self {
                Self::$default
            }
        }

        impl $name {
            pub fn minutes(self) -> u64 {
                match self {
                    $(Self::$variant => $value),+
                }
            }

            pub fn duration(self) -> Duration {
                Duration::from_secs(self.minutes() * 60)
            }
        }

        impl TryFrom<u64> for $name {
            type Error = String;

            fn try_from(value: u64) -> Result<Self, String> {
                match value {
                    $($value => Ok(Self::$variant),)+
                    other => Err(format!("expected {}, got {other}", $expected)),
                }
            }
        }
    };
}

minutes_enum!(
    MacMinutes,
    Fifteen,
    [5 => Five, 15 => Fifteen, 30 => Thirty],
    "5, 15 or 30"
);
minutes_enum!(
    GithubMinutes,
    Thirty,
    [15 => Fifteen, 30 => Thirty, 60 => Sixty],
    "15, 30 or 60"
);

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
#[serde(deny_unknown_fields)]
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
#[serde(deny_unknown_fields)]
pub struct Editor {
    pub kind: EditorKind,
    pub command: AbsolutePath,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Actions {
    pub apply: Launch,
    pub pull: Launch,
    pub diff: Launch,
    pub doctor: Launch,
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
        let program = PathBuf::from(program);
        if !program.is_absolute() {
            return Err(format!("program {program:?} must be an absolute path"));
        }
        Ok(Argv {
            program,
            args: argv.collect(),
        })
    }
}
