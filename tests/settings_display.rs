//! Standalone behavior of the settings value types.

use std::path::PathBuf;

use macbar::settings::{
    AbsolutePath, Argv, GithubMinutes, MacMinutes, NonEmpty, QuietHours, RelativePath, TimeOfDay,
};

fn time(text: &str) -> TimeOfDay {
    TimeOfDay::parse(text).expect("a valid time")
}

#[test]
fn quiet_hours_may_cross_midnight_and_ends_are_exclusive() {
    let night = QuietHours {
        enabled: true,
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
        enabled: true,
        from: time("09:00"),
        to: time("17:00"),
    };
    assert!(!day.contains(time("08:59")));
    assert!(day.contains(time("09:00")));
    assert!(day.contains(time("16:59")));
    assert!(!day.contains(time("17:00")));

    let all_day = QuietHours {
        enabled: true,
        from: time("22:00"),
        to: time("22:00"),
    };
    for at in ["00:00", "12:00", "21:59", "22:00", "23:59"] {
        assert!(all_day.contains(time(at)), "{at}");
    }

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
        "absolute preferences path"
    );
    assert!(
        RelativePath::try_from(PathBuf::from("../macbar.nix")).is_err(),
        "parent preferences path"
    );
    assert!(
        RelativePath::try_from(PathBuf::from("  ")).is_err(),
        "blank preferences path"
    );
    assert!(NonEmpty::try_from("  ".to_owned()).is_err(), "blank name");
    assert!(
        Argv::try_from(Vec::new()).is_err(),
        "an empty run is rejected"
    );
    assert!(
        Argv::try_from(vec!["rex".to_owned(), "run".to_owned()]).is_err(),
        "a relative program is rejected"
    );
}
