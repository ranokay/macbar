//! Display strings, descriptions and standalone value behavior for settings.

use std::path::PathBuf;

use macbar::settings::{
    AbsolutePath, Argv, ClickOpens, EditorKind, GithubMinutes, IconStyle, Launch, MacMinutes,
    NonEmpty, QuietHours, RelativePath, TimeOfDay,
};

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

fn time(text: &str) -> TimeOfDay {
    TimeOfDay::parse(text).expect("a valid time")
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

#[test]
fn quiet_hours_may_cross_midnight_and_ends_are_exclusive() {
    let night = QuietHours {
        from: time("22:00"),
        to: time("08:00"),
    };
    assert!(!night.contains(time("21:59")));
    assert!(night.contains(time("22:00")));
    assert!(night.contains(time("23:30")));
    assert!(night.contains(time("00:00")));
    assert!(night.contains(time("07:59")));
    assert!(!night.contains(time("08:00")));
    assert!(!night.contains(time("12:00")));

    let day = QuietHours {
        from: time("09:00"),
        to: time("17:00"),
    };
    assert!(!day.contains(time("08:59")));
    assert!(day.contains(time("09:00")));
    assert!(day.contains(time("16:59")));
    assert!(!day.contains(time("17:00")));

    assert_eq!(time("08:05").to_string(), "08:05");
    assert_eq!(time("00:00").minutes(), 0);
    assert_eq!(time("23:59").minutes(), 1439);
}

#[test]
fn time_of_day_parsing_is_strict() {
    for good in ["00:00", "08:05", "12:30", "23:59"] {
        assert!(TimeOfDay::parse(good).is_some(), "{good}");
    }
    for bad in [
        "8:00", "24:00", "22:60", "22:0", "2200", "22:00 ", " 22:00", "-1:00", "+5:00", "05:+0",
    ] {
        assert!(TimeOfDay::parse(bad).is_none(), "{bad}");
    }
    assert!(TimeOfDay::new(24, 0).is_none());
    assert!(TimeOfDay::new(0, 60).is_none());
}

#[test]
fn the_validated_newtypes_reject_their_bad_values() {
    assert_eq!(
        MacMinutes::try_from(7).expect_err("bad mac minutes"),
        "expected 5, 15 or 30, got 7"
    );
    assert_eq!(
        GithubMinutes::try_from(7).expect_err("bad github minutes"),
        "expected 15, 30 or 60, got 7"
    );
    assert!(
        TimeOfDay::try_from("8:00".to_owned()).is_err(),
        "empty minutes"
    );
    assert!(
        AbsolutePath::try_from(PathBuf::from("code")).is_err(),
        "relative command"
    );
    assert!(
        RelativePath::try_from(PathBuf::from("/etc/macbar.nix")).is_err(),
        "absolute declared_in"
    );
    assert!(
        RelativePath::try_from(PathBuf::from("../macbar.nix")).is_err(),
        "parent declared_in"
    );
    assert!(
        NonEmpty::try_from("  ".to_owned()).is_err(),
        "blank terminal"
    );
    assert!(
        Argv::try_from(Vec::new()).is_err(),
        "an empty run is rejected"
    );
    assert!(
        Argv::try_from(vec!["rex".to_owned(), "run".to_owned()]).is_err(),
        "a relative program is rejected"
    );
}
