//! Display strings and descriptions for settings values.

use std::path::PathBuf;

use macbar::settings::{Argv, ClickOpens, EditorKind, IconStyle, Launch, NonEmpty};

fn non_empty(value: &str) -> NonEmpty {
    NonEmpty::try_from(value.to_owned()).expect("a non-empty string")
}

fn open(target: &str) -> Launch {
    Launch::Open(non_empty(target))
}

fn run(argv: &[&str]) -> Launch {
    Launch::Run(
        Argv::try_from(argv.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>()).expect("argv"),
    )
}

#[test]
fn launch_describes_its_arguments() {
    let open = open("warp://tab_config/mac_apply?new_window=true");
    assert_eq!(
        open.describe(),
        "opens warp://tab_config/mac_apply?new_window=true"
    );

    let argv = Argv::try_from(
        [
            "/Applications/Rex.app/Contents/MacOS/rex",
            "run",
            "--",
            "mac",
            "doctor",
        ]
        .map(str::to_owned)
        .to_vec(),
    )
    .expect("absolute argv");
    assert_eq!(
        argv.program,
        PathBuf::from("/Applications/Rex.app/Contents/MacOS/rex")
    );
    assert_eq!(argv.args, ["run", "--", "mac", "doctor"]);
    assert_eq!(
        Launch::Run(argv).describe(),
        "runs /Applications/Rex.app/Contents/MacOS/rex run -- mac doctor"
    );

    let quoted = run(&["/bin/echo", "two words", ""]);
    assert_eq!(quoted.describe(), "runs /bin/echo \"two words\" \"\"");
}

#[test]
fn the_labels_are_the_ones_the_windows_show() {
    assert_eq!(IconStyle::Template.label(), "Ring (template)");
    assert_eq!(IconStyle::Colour.label(), "Ring, coloured by state");
    assert_eq!(ClickOpens::Map.label(), "the Map, failing rows first");
    assert_eq!(ClickOpens::Menu.label(), "the menu");
    assert_eq!(macbar::settings::MacMinutes::Five.label(), "5 minutes");
    assert_eq!(macbar::settings::MacMinutes::Thirty.label(), "30 minutes");
    assert_eq!(macbar::settings::GithubMinutes::Sixty.label(), "hour");
    assert_eq!(EditorKind::Vscode.label(), "VS Code");
    assert_eq!(EditorKind::Zed.label(), "Zed");
}
