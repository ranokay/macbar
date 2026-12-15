//! Labels and display strings for the settings contract types: how the
//! Settings window names values, how actions are described, and general
//! formatting for paths, strings and times.

use std::fmt;

use super::{
    ClickOpens, Editor, EditorKind, GithubMinutes, IconStyle, Launch, MacMinutes, NonEmpty,
    RelativePath, TimeOfDay,
};

impl MacMinutes {
    pub fn label(self) -> String {
        format!("{} minutes", self as u64)
    }
}

impl GithubMinutes {
    pub fn label(self) -> String {
        match self {
            GithubMinutes::Sixty => "hour".to_owned(),
            other => format!("{} minutes", other as u64),
        }
    }
}

impl ClickOpens {
    pub fn label(self) -> &'static str {
        match self {
            ClickOpens::Map => "the Map, failing rows first",
            ClickOpens::Menu => "the menu",
        }
    }
}

impl IconStyle {
    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Template => "Ring (template)",
            IconStyle::Colour => "Ring, coloured by state",
        }
    }
}

impl EditorKind {
    pub fn label(self) -> &'static str {
        match self {
            EditorKind::Vscode => "VS Code",
            EditorKind::Zed => "Zed",
        }
    }
}

impl Editor {
    /// How an error from the editor names the CLI: "VS Code's code" or "Zed".
    pub fn label_command(&self) -> String {
        match self.kind {
            EditorKind::Vscode => "VS Code's code".to_owned(),
            EditorKind::Zed => "Zed".to_owned(),
        }
    }
}

impl Launch {
    /// How the Settings window describes the launch, after the `mac` command.
    pub fn describe(&self) -> String {
        match self {
            Launch::Open(target) => format!("opens {target}"),
            Launch::Run(argv) => {
                let mut words = vec![quoted(&argv.program.to_string_lossy())];
                words.extend(argv.args.iter().map(|arg| quoted(arg)));
                format!("runs {}", words.join(" "))
            }
        }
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

impl fmt::Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_path().display())
    }
}

impl fmt::Display for NonEmpty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes() / 60, self.minutes() % 60)
    }
}
