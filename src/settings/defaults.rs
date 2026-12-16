//! Default values for the settings contract when no `--settings` file is given,
//! and the defaults of the preferences file.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{
    Actions, Argv, Checks, ClickOpens, Declared, Editor, EditorRun, IconStyle, Launch, NonEmpty,
    Notify, Preferences, QuietHours, RelativePath, Settings, Terminal, TimeOfDay,
};

const DEFAULT_PREFERENCES: &str = "modules/home/macbar.json";

impl Default for Settings {
    fn default() -> Self {
        let terminal = warp_terminal();
        let editor = vscode_editor();
        let declared = Declared {
            preferences: RelativePath(PathBuf::from(DEFAULT_PREFERENCES)),
            terminals: BTreeMap::from([("Warp".to_owned(), terminal.clone())]),
            editors: BTreeMap::from([
                ("VS Code".to_owned(), editor.clone()),
                ("Zed".to_owned(), zed_editor()),
            ]),
        };
        let preferences = declared.default_preferences();
        Settings {
            declared,
            preferences,
            terminal,
            editor,
        }
    }
}

impl Default for Declared {
    fn default() -> Self {
        Declared {
            preferences: RelativePath(PathBuf::from(DEFAULT_PREFERENCES)),
            terminals: BTreeMap::from([("Warp".to_owned(), warp_terminal())]),
            editors: BTreeMap::from([
                ("VS Code".to_owned(), vscode_editor()),
                ("Zed".to_owned(), zed_editor()),
            ]),
        }
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            icon: IconStyle::Template,
            checks: Checks::default(),
            notify: Notify::default(),
            terminal: NonEmpty::trusted("Warp"),
            editor: NonEmpty::trusted("VS Code"),
        }
    }
}

impl Default for Notify {
    fn default() -> Self {
        Notify {
            doctor_fails: true,
            doctor_warns: false,
            update_passing: false,
            login_waiting: true,
            click_opens: ClickOpens::Map,
            quiet_hours: QuietHours::default(),
        }
    }
}

impl Default for QuietHours {
    fn default() -> Self {
        QuietHours {
            enabled: false,
            from: TimeOfDay { minutes: 22 * 60 },
            to: TimeOfDay { minutes: 8 * 60 },
        }
    }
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

impl Launch {
    fn warp(name: &str) -> Launch {
        Launch::Open(NonEmpty::trusted(format!(
            "warp://tab_config/mac_{name}?new_window=true"
        )))
    }
}

fn warp_terminal() -> Terminal {
    Terminal {
        bundle_id: NonEmpty::trusted("dev.warp.Warp-Stable"),
        actions: Actions::default(),
    }
}

fn vscode_editor() -> Editor {
    Editor {
        bundle_id: NonEmpty::trusted("com.microsoft.VSCode"),
        run: editor_run(
            "/usr/bin/open",
            &[
                "-n",
                "-b",
                "com.microsoft.VSCode",
                "--args",
                "--goto",
                "{file}",
            ],
        ),
    }
}

fn zed_editor() -> Editor {
    Editor {
        bundle_id: NonEmpty::trusted("dev.zed.Zed"),
        run: editor_run("/usr/bin/open", &["zed://file{file}"]),
    }
}

fn editor_run(program: &str, args: &[&str]) -> EditorRun {
    EditorRun(Argv {
        program: PathBuf::from(program),
        args: args.iter().map(|arg| (*arg).to_owned()).collect(),
    })
}
