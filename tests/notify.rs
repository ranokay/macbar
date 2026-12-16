use std::collections::BTreeSet;

use macbar::notify::{Notice, Notifier};
use macbar::report::{Checks, DoctorRow, UpdatePr, Updates, Verdict};
use macbar::settings::{ClickOpens, Notify, QuietHours, TimeOfDay};
use macbar::signals::Signals;

fn time(text: &str) -> TimeOfDay {
    TimeOfDay::parse(text).expect("a valid time")
}

fn config(tune: impl FnOnce(&mut Notify)) -> Notify {
    let mut notify = Notify {
        doctor_fails: false,
        doctor_warns: false,
        update_passing: false,
        login_waiting: false,
        click_opens: ClickOpens::Map,
        quiet_hours: QuietHours {
            enabled: false,
            from: time("22:00"),
            to: time("08:00"),
        },
    };
    tune(&mut notify);
    notify
}

fn row(id: &str, status: Verdict) -> DoctorRow {
    DoctorRow {
        id: id.to_owned(),
        status,
        detail: format!("{id} detail"),
        items: Vec::new(),
    }
}

fn doctor(rows: Vec<DoctorRow>) -> Signals {
    Signals {
        doctor: Some(Ok(rows)),
        ..Signals::default()
    }
}

fn pr(number: u64, checks: Checks) -> UpdatePr {
    UpdatePr {
        number,
        title: format!("PR {number}"),
        url: format!("https://github.com/ranokay/dotfiles/pull/{number}"),
        checks,
    }
}

fn updates(prs: Vec<UpdatePr>) -> Signals {
    Signals {
        updates: Some(Ok(Updates {
            prs,
            commits_behind_main: Some(0),
            checkout_behind_main: Some(0),
        })),
        ..Signals::default()
    }
}

fn bodies(notices: &[Notice]) -> Vec<&str> {
    notices.iter().map(|notice| notice.body.as_str()).collect()
}

#[test]
fn signals_expose_failing_and_warning_rows() {
    let signals = doctor(vec![
        row("nix-daemon", Verdict::Fail),
        row("taps", Verdict::Warn),
        row("disk", Verdict::Ok),
    ]);
    assert_eq!(signals.failing(), BTreeSet::from(["nix-daemon".to_owned()]));
    assert_eq!(signals.warning(), BTreeSet::from(["taps".to_owned()]));
}

#[test]
fn doctor_fails_notify_once_per_new_failing_set() {
    let noon = time("12:00");
    let mut notifier = Notifier::new(config(|notify| notify.doctor_fails = true));
    let nix = doctor(vec![row("nix-daemon", Verdict::Fail)]);
    let first = notifier.observe(&nix, noon);
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].id, "macbar-problem");
    assert_eq!(first[0].title, "Your Mac needs attention");
    assert_eq!(bodies(&first), ["nix-daemon: nix-daemon detail"]);
    assert!(notifier.observe(&nix, noon).is_empty(), "never repeats");
    let more = doctor(vec![
        row("nix-daemon", Verdict::Fail),
        row("taps", Verdict::Fail),
    ]);
    assert_eq!(
        bodies(&notifier.observe(&more, noon)),
        ["taps: taps detail"]
    );
    let only_taps = doctor(vec![row("taps", Verdict::Fail)]);
    assert!(notifier.observe(&only_taps, noon).is_empty());
    // A row that recovered and fails again is new again.
    assert_eq!(
        bodies(&notifier.observe(&nix, noon)),
        ["nix-daemon: nix-daemon detail"]
    );

    let mut quiet = Notifier::new(config(|_| {}));
    assert!(quiet.observe(&nix, noon).is_empty(), "toggled off");
}

#[test]
fn doctor_warns_notifies_new_warnings_including_session() {
    let noon = time("12:00");
    let mut notifier = Notifier::new(config(|notify| notify.doctor_warns = true));
    let taps = doctor(vec![row("taps", Verdict::Warn)]);
    let notices = notifier.observe(&taps, noon);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].id, "macbar-warning");
    assert_eq!(notices[0].title, "mac doctor reported warnings");
    assert_eq!(bodies(&notices), ["taps: taps detail"]);
    assert!(notifier.observe(&taps, noon).is_empty());

    let session = doctor(vec![
        row("taps", Verdict::Warn),
        row("session", Verdict::Warn),
    ]);
    let notices = notifier.observe(&session, noon);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].id, "macbar-warning");
    assert_eq!(bodies(&notices), ["session: session detail"]);
    assert!(notifier.observe(&session, noon).is_empty());

    let brew = doctor(vec![
        row("taps", Verdict::Warn),
        row("session", Verdict::Warn),
        row("brew", Verdict::Warn),
    ]);
    assert_eq!(
        bodies(&notifier.observe(&brew, noon)),
        ["brew: brew detail"]
    );

    let clear = doctor(vec![
        row("taps", Verdict::Ok),
        row("session", Verdict::Ok),
        row("brew", Verdict::Ok),
    ]);
    assert!(notifier.observe(&clear, noon).is_empty());
    let again = notifier.observe(&taps, noon);
    assert_eq!(again[0].id, "macbar-warning");
}

#[test]
fn login_waiting_owns_the_session_row_when_both_rules_are_on() {
    let noon = time("12:00");
    let mut notifier = Notifier::new(config(|notify| {
        notify.doctor_warns = true;
        notify.login_waiting = true;
    }));
    let session = doctor(vec![row("session", Verdict::Warn)]);
    let notices = notifier.observe(&session, noon);
    assert_eq!(notices.len(), 1, "only Log out to finish posts");
    assert_eq!(notices[0].id, "macbar-login");
    assert!(notifier.observe(&session, noon).is_empty());

    let both = doctor(vec![
        row("session", Verdict::Warn),
        row("taps", Verdict::Warn),
    ]);
    let notices = notifier.observe(&both, noon);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].id, "macbar-warning");
    assert_eq!(bodies(&notices), ["taps: taps detail"]);
}

#[test]
fn login_waiting_notifies_when_the_session_row_turns_warn() {
    let noon = time("12:00");
    let mut notifier = Notifier::new(config(|notify| notify.login_waiting = true));
    let clear = doctor(vec![row("session", Verdict::Ok)]);
    assert!(notifier.observe(&clear, noon).is_empty());
    let waiting = doctor(vec![row("session", Verdict::Warn)]);
    assert_eq!(
        bodies(&notifier.observe(&waiting, noon)),
        ["session: session detail"]
    );
    assert!(notifier.observe(&waiting, noon).is_empty());
    assert!(notifier.observe(&clear, noon).is_empty());
    assert_eq!(notifier.observe(&waiting, noon)[0].id, "macbar-login");
    let mut off = Notifier::new(config(|_| {}));
    assert!(off.observe(&waiting, noon).is_empty());
}

#[test]
fn update_passing_notifies_only_when_checks_turn_passing() {
    let noon = time("12:00");
    let mut notifier = Notifier::new(config(|notify| notify.update_passing = true));
    // The first reading is a baseline, even when it is already passing.
    assert!(
        notifier
            .observe(&updates(vec![pr(1, Checks::Passing)]), noon)
            .is_empty()
    );
    assert!(
        notifier
            .observe(&updates(vec![pr(1, Checks::Pending)]), noon)
            .is_empty()
    );
    let notices = notifier.observe(&updates(vec![pr(1, Checks::Passing)]), noon);
    assert_eq!(notices.len(), 1);
    assert_eq!(notices[0].id, "macbar-update");
    assert_eq!(notices[0].title, "Update PR checks passed");
    assert_eq!(bodies(&notices), ["#1 PR 1 passed its checks"]);
    assert!(
        notifier
            .observe(&updates(vec![pr(1, Checks::Passing)]), noon)
            .is_empty(),
        "never repeats while passing"
    );

    assert!(
        notifier
            .observe(
                &updates(vec![
                    pr(1, Checks::Failing),
                    pr(2, Checks::Pending),
                    pr(3, Checks::Failing),
                ]),
                noon
            )
            .is_empty()
    );
    let notices = notifier.observe(
        &updates(vec![
            pr(1, Checks::Passing),
            pr(2, Checks::Passing),
            pr(3, Checks::Failing),
        ]),
        noon,
    );
    assert_eq!(
        bodies(&notices),
        ["2 update PRs passed their checks: #1, #2"]
    );
    assert_eq!(notices.len(), 1);

    // An unreadable updates reading does not look like every PR disappearing.
    let failed = Signals {
        updates: Some(Err(macbar::mac::Failure {
            subcommand: macbar::mac::Subcommand::Updates,
            reason: "gh is not signed in".to_owned(),
        })),
        ..Signals::default()
    };
    assert!(notifier.observe(&failed, noon).is_empty());
    let notices = notifier.observe(&updates(vec![pr(3, Checks::Passing)]), noon);
    assert_eq!(
        bodies(&notices),
        ["#3 PR 3 passed its checks"],
        "an unreadable reading keeps the last checks it saw"
    );

    let mut off = Notifier::new(config(|_| {}));
    assert!(
        off.observe(&updates(vec![pr(1, Checks::Pending)]), noon)
            .is_empty()
    );
    assert!(
        off.observe(&updates(vec![pr(1, Checks::Passing)]), noon)
            .is_empty()
    );
}

#[test]
fn quiet_hours_crossing_midnight_suppress_without_replaying() {
    let night = QuietHours {
        enabled: true,
        from: time("22:00"),
        to: time("08:00"),
    };
    let mut notifier = Notifier::new(config(|notify| {
        notify.doctor_fails = true;
        notify.quiet_hours = night;
    }));
    let failing = doctor(vec![row("nix-daemon", Verdict::Fail)]);
    assert!(
        notifier.observe(&failing, time("23:30")).is_empty(),
        "inside the window nothing posts"
    );
    assert!(
        notifier.observe(&failing, time("12:00")).is_empty(),
        "the transition seen during quiet hours is not replayed"
    );
    let clear = doctor(vec![row("nix-daemon", Verdict::Ok)]);
    assert!(notifier.observe(&clear, time("12:00")).is_empty());
    let notices = notifier.observe(&failing, time("12:01"));
    assert_eq!(bodies(&notices), ["nix-daemon: nix-daemon detail"]);

    let mut early = Notifier::new(config(|notify| {
        notify.doctor_fails = true;
        notify.quiet_hours = night;
    }));
    assert!(
        early.observe(&failing, time("21:59")).len() == 1,
        "just before quiet hours posts"
    );
    let mut morning = Notifier::new(config(|notify| {
        notify.doctor_fails = true;
        notify.quiet_hours = night;
    }));
    assert!(
        morning.observe(&failing, time("07:59")).is_empty(),
        "still inside quiet hours before 08:00"
    );
    let mut after = Notifier::new(config(|notify| {
        notify.doctor_fails = true;
        notify.quiet_hours = night;
    }));
    assert!(
        after.observe(&failing, time("08:00")).len() == 1,
        "08:00 is the exclusive end of the window"
    );
}

#[test]
fn turning_a_rule_on_does_not_announce_a_state_that_already_existed() {
    let noon = time("12:00");
    let failing = doctor(vec![row("nix-daemon", Verdict::Fail)]);
    let mut doctor_rules = Notifier::new(config(|_| {}));
    assert!(doctor_rules.observe(&failing, noon).is_empty());
    doctor_rules.set_config(config(|notify| notify.doctor_fails = true));
    assert!(
        doctor_rules.observe(&failing, noon).is_empty(),
        "the failing row existed before the rule was on"
    );
    let more = doctor(vec![
        row("nix-daemon", Verdict::Fail),
        row("taps", Verdict::Fail),
    ]);
    assert_eq!(
        bodies(&doctor_rules.observe(&more, noon)),
        ["taps: taps detail"],
        "only a new transition notifies"
    );

    let passing = updates(vec![pr(1, Checks::Passing)]);
    let mut update_rules = Notifier::new(config(|_| {}));
    assert!(update_rules.observe(&passing, noon).is_empty());
    update_rules.set_config(config(|notify| notify.update_passing = true));
    assert!(
        update_rules.observe(&passing, noon).is_empty(),
        "the passing PR existed before the rule was on"
    );
    assert!(
        update_rules
            .observe(&updates(vec![pr(1, Checks::Pending)]), noon)
            .is_empty()
    );
    assert_eq!(
        bodies(&update_rules.observe(&passing, noon)),
        ["#1 PR 1 passed its checks"]
    );
}
