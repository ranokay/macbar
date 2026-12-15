//! Default values for the Settings contract when no `--settings` file is given.

use std::path::PathBuf;

use super::{
    Actions, Checks, ClickOpens, DEFAULT_DECLARED_IN, Editor, EditorCommand, EditorKind, IconStyle,
    Launch, NonEmpty, Notify, RelativePath, Settings,
};

impl Default for Settings {
    fn default() -> Self {
        Settings {
            declared_in: RelativePath(PathBuf::from(DEFAULT_DECLARED_IN)),
            checks: Checks::default(),
            notify: Notify::default(),
            terminal: NonEmpty::trusted("Warp"),
            actions: Actions::default(),
            editor: Editor {
                kind: EditorKind::Vscode,
                command: EditorCommand::OnPath(NonEmpty::trusted("code")),
            },
            icon: IconStyle::Template,
        }
    }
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
