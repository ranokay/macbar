//! The two settings files `docs/settings.md` defines: the declared settings
//! passed as `--settings <path>`, which Nix generates, and the preferences
//! file in the dotfiles checkout that the Settings window reads and writes.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::de::{self, Deserializer};
use serde::{Deserialize, Serialize};

use crate::launch::url_path;
use crate::menu::ActionName;

mod defaults;

fn parse_strict<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, String> {
    let mut deserializer = serde_json::Deserializer::from_str(text);
    let value = serde_path_to_error::deserialize(&mut deserializer).map_err(|err| {
        if err.path().iter().next().is_none() {
            err.inner().to_string()
        } else {
            format!("{}: {}", err.path(), err.inner())
        }
    })?;
    deserializer.end().map_err(|err| err.to_string())?;
    Ok(value)
}

/// The declared settings: where the preferences live, the terminals and the
/// editors macbar can use. macbar only reads this file.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Declared {
    pub preferences: RelativePath,
    #[serde(deserialize_with = "named")]
    pub terminals: BTreeMap<String, Terminal>,
    #[serde(deserialize_with = "named")]
    pub editors: BTreeMap<String, Editor>,
}

/// At least one entry, each under the name the Settings window shows.
fn named<'de, D, T>(deserializer: D) -> Result<BTreeMap<String, T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    let entries = BTreeMap::<String, T>::deserialize(deserializer)?;
    if entries.is_empty() {
        return Err(de::Error::custom("must declare at least one"));
    }
    if entries.keys().any(|name| name.trim().is_empty()) {
        return Err(de::Error::custom("a name must not be empty"));
    }
    Ok(entries)
}

impl Declared {
    pub fn parse(text: &str) -> Result<Declared, String> {
        parse_strict(text)
    }

    pub fn load(path: &Path) -> Result<Declared, String> {
        let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Declared::parse(&text).map_err(|err| format!("{}: {err}", path.display()))
    }

    pub fn preferences_path(&self, checkout: &Path) -> PathBuf {
        checkout.join(self.preferences.as_path())
    }

    /// The defaults docs/settings.md states, with Warp or VS Code replaced by
    /// the first declared terminal or editor when they are missing.
    pub fn default_preferences(&self) -> Preferences {
        let mut preferences = Preferences::default();
        if !self.terminals.contains_key(preferences.terminal.as_str())
            && let Some(name) = self.terminals.keys().next()
        {
            preferences.terminal = NonEmpty(name.clone());
        }
        if !self.editors.contains_key(preferences.editor.as_str())
            && let Some(name) = self.editors.keys().next()
        {
            preferences.editor = NonEmpty(name.clone());
        }
        preferences
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terminal {
    pub bundle_id: NonEmpty,
    pub actions: Actions,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Editor {
    pub bundle_id: NonEmpty,
    pub run: EditorRun,
}

impl Editor {
    pub fn program(&self) -> &Path {
        &self.run.0.program
    }

    /// The program's arguments to open `path`, at `line` when one is known. A
    /// path holding a colon opens without it, since the editor would read the
    /// colon as the start of a line number.
    pub fn args(&self, path: &Path, line: Option<u64>) -> Vec<OsString> {
        let line = line.filter(|_| !path.as_os_str().as_bytes().contains(&b':'));
        self.run
            .0
            .args
            .iter()
            .map(|argument| with_file(argument, path, line))
            .collect()
    }
}

const FILE: &str = "{file}";

/// An editor's argv, with `{file}` in it exactly once.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct EditorRun(Argv);

impl TryFrom<Vec<String>> for EditorRun {
    type Error = String;

    fn try_from(argv: Vec<String>) -> Result<Self, String> {
        let argv = Argv::try_from(argv)?;
        match argv.args.iter().map(|arg| arg.matches(FILE).count()).sum() {
            1 => Ok(Self(argv)),
            found => Err(format!(
                "expected {FILE} exactly once in the arguments, got {found}"
            )),
        }
    }
}

fn with_file(argument: &str, path: &Path, line: Option<u64>) -> OsString {
    let Some((before, after)) = argument.split_once(FILE) else {
        return argument.into();
    };
    let mut expanded = OsString::from(before);
    if before.contains("://") {
        expanded.push(url_path(path));
    } else {
        expanded.push(path);
    }
    if let Some(line) = line {
        expanded.push(format!(":{line}"));
    }
    expanded.push(after);
    expanded
}

/// The preferences file: everything the Settings window changes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    pub icon: IconStyle,
    pub checks: Checks,
    pub notify: Notify,
    pub terminal: NonEmpty,
    pub editor: NonEmpty,
}

impl Preferences {
    pub fn parse(text: &str) -> Result<Preferences, String> {
        parse_strict(text)
    }

    pub fn load(path: &Path) -> Result<Preferences, String> {
        let text = fs::read_to_string(path).map_err(|err| format!("{}: {err}", path.display()))?;
        Preferences::parse(&text).map_err(|err| format!("{}: {err}", path.display()))
    }

    /// The file as macbar writes it, which is also how the dotfiles format it.
    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self)
            .map(|json| json + "\n")
            .map_err(|err| err.to_string())
    }
}

/// An edit made in the Settings window: the preferences it showed, and what
/// they should become.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Edit {
    pub from: Preferences,
    pub to: Preferences,
}

impl Edit {
    pub fn parse(text: &str) -> Result<Edit, String> {
        parse_strict(text)
    }
}

/// A validated selection of a declared terminal and editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    declared: Declared,
    preferences: Preferences,
    terminal: Terminal,
    editor: Editor,
}

impl Settings {
    /// The only way to make a `Settings`: checks that the preferred terminal
    /// and editor exist in the declared settings.
    pub fn new(declared: Declared, preferences: Preferences) -> Result<Settings, String> {
        let Some(terminal) = declared.terminals.get(preferences.terminal.as_str()) else {
            return Err(format!(
                "terminal: no declared terminal named \"{}\"; choose a declared terminal",
                preferences.terminal
            ));
        };
        let Some(editor) = declared.editors.get(preferences.editor.as_str()) else {
            return Err(format!(
                "editor: no declared editor named \"{}\"; choose a declared editor",
                preferences.editor
            ));
        };
        Ok(Settings {
            terminal: terminal.clone(),
            editor: editor.clone(),
            declared,
            preferences,
        })
    }

    /// Loads the declared settings at `declared_path` and the preferences they
    /// name in `checkout`.
    pub fn load(declared_path: &Path, checkout: &Path) -> Result<Settings, String> {
        let declared = Declared::load(declared_path)?;
        let preferences_path = declared.preferences_path(checkout);
        let preferences = Preferences::load(&preferences_path)?;
        Settings::new(declared, preferences)
            .map_err(|err| format!("{}: {err}", preferences_path.display()))
    }

    pub fn declared(&self) -> &Declared {
        &self.declared
    }

    pub fn preferences(&self) -> &Preferences {
        &self.preferences
    }

    pub fn terminal(&self) -> &Terminal {
        &self.terminal
    }

    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    pub fn terminal_name(&self) -> &str {
        self.preferences.terminal.as_str()
    }

    pub fn editor_name(&self) -> &str {
        self.preferences.editor.as_str()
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

impl std::fmt::Display for RelativePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_path().display())
    }
}

/// A non-empty display name or open target.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl PartialEq<str> for NonEmpty {
    fn eq(&self, other: &str) -> bool {
        self.as_str() == other
    }
}

impl PartialEq<&str> for NonEmpty {
    fn eq(&self, other: &&str) -> bool {
        self.as_str() == *other
    }
}

impl std::fmt::Display for NonEmpty {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Checks {
    pub mac_minutes: MacMinutes,
    pub github_minutes: GithubMinutes,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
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

impl From<MacMinutes> for u64 {
    fn from(minutes: MacMinutes) -> u64 {
        minutes as u64
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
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

impl From<GithubMinutes> for u64 {
    fn from(minutes: GithubMinutes) -> u64 {
        minutes as u64
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notify {
    pub doctor_fails: bool,
    pub doctor_warns: bool,
    pub update_passing: bool,
    pub login_waiting: bool,
    pub click_opens: ClickOpens,
    pub quiet_hours: QuietHours,
}

impl Notify {
    /// Whether `at` falls inside enabled quiet hours.
    pub fn is_quiet(self, at: TimeOfDay) -> bool {
        self.quiet_hours.enabled && self.quiet_hours.contains(at)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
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

impl Serialize for TimeOfDay {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.collect_str(self)
    }
}

impl std::fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes() / 60, self.minutes() % 60)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuietHours {
    pub enabled: bool,
    pub from: TimeOfDay,
    pub to: TimeOfDay,
}

impl QuietHours {
    /// Whether `time` falls in `[from, to)`. A window whose end is before its
    /// start crosses midnight; equal times mean the whole day.
    pub fn contains(self, time: TimeOfDay) -> bool {
        let (from, to, now) = (self.from.minutes(), self.to.minutes(), time.minutes());
        if from == to {
            true
        } else if from < to {
            (from..to).contains(&now)
        } else {
            now >= from || now < to
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum IconStyle {
    Template,
    Colour,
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
        let program = PathBuf::from(program);
        if !program.is_absolute() {
            return Err(format!("expected an absolute path, got {program:?}"));
        }
        Ok(Argv {
            program,
            args: argv.collect(),
        })
    }
}
