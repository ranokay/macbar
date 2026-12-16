//! The two settings files `docs/settings.md` defines: the declared settings
//! passed as `--settings <path>`, which Nix generates, and the preferences
//! file in the dotfiles checkout that the Settings window reads and writes.

use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::fmt::Write as _;
use std::fs;
use std::ops::Deref;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use serde::de::{self, Deserializer, MapAccess, Visitor};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Declared {
    pub preferences: RelativePath,
    pub terminals: BTreeMap<String, Terminal>,
    pub editors: BTreeMap<String, Editor>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeclaredSpec {
    preferences: RelativePath,
    terminals: NamedMap<Terminal>,
    editors: NamedMap<Editor>,
}

impl<'de> Deserialize<'de> for Declared {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let spec = DeclaredSpec::deserialize(deserializer)?;
        Ok(Declared {
            preferences: spec.preferences,
            terminals: spec.terminals.0,
            editors: spec.editors.0,
        })
    }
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

/// A named entry in the declared maps; names are non-empty and unique, and
/// each map must have at least one entry.
struct NamedMap<T>(BTreeMap<String, T>);

impl<'de, T: Deserialize<'de>> Deserialize<'de> for NamedMap<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct NamedMapVisitor<T>(std::marker::PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for NamedMapVisitor<T> {
            type Value = NamedMap<T>;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a non-empty object of named entries")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: MapAccess<'de>,
            {
                let mut values = BTreeMap::new();
                while let Some((name, value)) = map.next_entry::<String, T>()? {
                    if name.trim().is_empty() {
                        return Err(de::Error::custom("must not be empty"));
                    }
                    if values.insert(name.clone(), value).is_some() {
                        return Err(de::Error::custom(format!("duplicate name {name:?}")));
                    }
                }
                if values.is_empty() {
                    return Err(de::Error::custom("must declare at least one"));
                }
                Ok(NamedMap(values))
            }
        }

        deserializer.deserialize_map(NamedMapVisitor(std::marker::PhantomData))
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
        &self.run.program
    }

    /// Builds the argv for `path`, at `line` when one is known and the path
    /// itself holds no colon.
    pub fn argv(&self, path: &Path, line: Option<u64>) -> EditorArgv {
        let mut target = path.as_os_str().to_os_string();
        if !target.as_encoded_bytes().contains(&b':')
            && let Some(line) = line
        {
            target.push(format!(":{line}"));
        }
        let args = self
            .run
            .args
            .iter()
            .map(|argument| {
                if argument.contains("{file}") {
                    expand_file(argument, &target)
                } else {
                    OsString::from(argument)
                }
            })
            .collect();
        EditorArgv {
            program: self.run.program.clone(),
            args,
        }
    }
}

/// An editor argument list with exactly one `{file}` placeholder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorRun(Argv);

impl Deref for EditorRun {
    type Target = Argv;

    fn deref(&self) -> &Argv {
        &self.0
    }
}

impl TryFrom<Vec<String>> for EditorRun {
    type Error = String;

    fn try_from(argv: Vec<String>) -> Result<Self, String> {
        let argv = Argv::try_from(argv)?;
        let placeholders = argv
            .args
            .iter()
            .filter(|argument| argument.contains("{file}"))
            .count();
        if placeholders != 1 {
            return Err(format!(
                "expected exactly one argument containing {{file}}, got {placeholders}"
            ));
        }
        Ok(Self(argv))
    }
}

impl<'de> Deserialize<'de> for EditorRun {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let argv = Vec::<String>::deserialize(deserializer)?;
        EditorRun::try_from(argv).map_err(de::Error::custom)
    }
}

/// The full argv [`Editor::argv`] builds: the absolute program and its
/// arguments, with the path filled in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditorArgv {
    pub program: PathBuf,
    pub args: Vec<OsString>,
}

fn expand_file(template: &str, path: &OsStr) -> OsString {
    let mut expanded = OsString::new();
    for (index, part) in template.split("{file}").enumerate() {
        if index > 0 {
            expanded.push(path);
        }
        expanded.push(part);
    }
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

    /// The exact bytes macbar writes: two-space indent, fields in
    /// docs/settings.md order, trailing newline.
    pub fn to_json(&self) -> String {
        let notify = &self.notify;
        let quiet = &notify.quiet_hours;
        let mut out = String::new();
        let _ = writeln!(out, "{{");
        let _ = writeln!(out, "  \"icon\": {},", json_string(self.icon.name()));
        let _ = writeln!(out, "  \"checks\": {{");
        let _ = writeln!(
            out,
            "    \"mac_minutes\": {},",
            self.checks.mac_minutes as u64
        );
        let _ = writeln!(
            out,
            "    \"github_minutes\": {}",
            self.checks.github_minutes as u64
        );
        let _ = writeln!(out, "  }},");
        let _ = writeln!(out, "  \"notify\": {{");
        let _ = writeln!(out, "    \"doctor_fails\": {},", notify.doctor_fails);
        let _ = writeln!(out, "    \"doctor_warns\": {},", notify.doctor_warns);
        let _ = writeln!(out, "    \"update_passing\": {},", notify.update_passing);
        let _ = writeln!(out, "    \"login_waiting\": {},", notify.login_waiting);
        let _ = writeln!(
            out,
            "    \"click_opens\": {},",
            json_string(notify.click_opens.name())
        );
        let _ = writeln!(out, "    \"quiet_hours\": {{");
        let _ = writeln!(out, "      \"enabled\": {},", quiet.enabled);
        let _ = writeln!(
            out,
            "      \"from\": {},",
            json_string(&quiet.from.to_string())
        );
        let _ = writeln!(out, "      \"to\": {}", json_string(&quiet.to.to_string()));
        let _ = writeln!(out, "    }}");
        let _ = writeln!(out, "  }},");
        let _ = writeln!(
            out,
            "  \"terminal\": {},",
            json_string(self.terminal.as_str())
        );
        let _ = writeln!(out, "  \"editor\": {}", json_string(self.editor.as_str()));
        let _ = writeln!(out, "}}");
        out
    }

    /// The preferences as the JSON value the Settings window shows.
    pub fn to_value(&self) -> Value {
        let notify = &self.notify;
        let quiet = &notify.quiet_hours;
        json!({
            "icon": self.icon.name(),
            "checks": {
                "mac_minutes": self.checks.mac_minutes as u64,
                "github_minutes": self.checks.github_minutes as u64,
            },
            "notify": {
                "doctor_fails": notify.doctor_fails,
                "doctor_warns": notify.doctor_warns,
                "update_passing": notify.update_passing,
                "login_waiting": notify.login_waiting,
                "click_opens": notify.click_opens.name(),
                "quiet_hours": {
                    "enabled": quiet.enabled,
                    "from": quiet.from.to_string(),
                    "to": quiet.to.to_string(),
                },
            },
            "terminal": self.terminal.as_str(),
            "editor": self.editor.as_str(),
        })
    }
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for c in value.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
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

/// An absolute path, such as an argv program.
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

impl std::fmt::Display for RelativePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_path().display())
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

impl Serialize for NonEmpty {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(self.as_str())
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

impl Serialize for MacMinutes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_u64(*self as u64)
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

impl Serialize for GithubMinutes {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_u64(*self as u64)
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

impl ClickOpens {
    fn name(self) -> &'static str {
        match self {
            ClickOpens::Map => "map",
            ClickOpens::Menu => "menu",
        }
    }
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

impl IconStyle {
    fn name(self) -> &'static str {
        match self {
            IconStyle::Template => "template",
            IconStyle::Colour => "colour",
        }
    }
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
