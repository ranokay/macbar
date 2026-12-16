use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use macbar::schedule::{Due, Observation, Schedule};

const IDLE: Due = Due {
    local: false,
    updates: false,
};

struct Clock {
    wall: SystemTime,
    awake: Instant,
    system: Option<PathBuf>,
    head: Option<String>,
}

impl Clock {
    fn new() -> Self {
        Clock {
            wall: SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000),
            awake: Instant::now(),
            system: Some(PathBuf::from("/nix/store/a-darwin-system")),
            head: Some("aaaa".to_owned()),
        }
    }

    fn pass(&mut self, seconds: u64) {
        self.wall += Duration::from_secs(seconds);
        self.awake += Duration::from_secs(seconds);
    }

    fn sleep(&mut self, seconds: u64) {
        self.wall += Duration::from_secs(seconds);
    }

    fn observation(&self) -> Observation {
        Observation {
            wall: self.wall,
            awake: self.awake,
            system: self.system.clone(),
            head: self.head.clone(),
        }
    }
}

fn tick(schedule: &mut Schedule, clock: &Clock, running: Due) -> Due {
    schedule.observe(clock.observation());
    schedule.start(running, clock.wall)
}

fn started() -> (Schedule, Clock) {
    let mut schedule = new_schedule(15 * 60, 30 * 60);
    let clock = Clock::new();
    let both = Due {
        local: true,
        updates: true,
    };
    assert_eq!(tick(&mut schedule, &clock, IDLE), both);
    (schedule, clock)
}

fn new_schedule(local_seconds: u64, updates_seconds: u64) -> Schedule {
    Schedule::new(
        Duration::from_secs(local_seconds),
        Duration::from_secs(updates_seconds),
    )
}

#[test]
fn local_signals_refresh_every_15_minutes_and_updates_every_30() {
    let (mut schedule, mut clock) = started();
    clock.pass(14 * 60 + 55);
    assert_eq!(tick(&mut schedule, &clock, IDLE), IDLE);
    clock.pass(5);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: false
        }
    );
    clock.pass(15 * 60);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: true
        }
    );
}

#[test]
fn the_settings_intervals_decide_when_each_group_is_due() {
    let mut schedule = new_schedule(5 * 60, 60 * 60);
    let clock = Clock::new();
    let both = Due {
        local: true,
        updates: true,
    };
    assert_eq!(tick(&mut schedule, &clock, IDLE), both);
    let mut clock = clock;
    clock.pass(4 * 60 + 55);
    assert_eq!(tick(&mut schedule, &clock, IDLE), IDLE);
    clock.pass(5);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: false
        }
    );
    clock.pass(5 * 60);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: false
        }
    );
    clock.pass(50 * 60);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: true
        }
    );
}

#[test]
fn waking_a_moving_head_or_a_new_system_refresh_local_signals_at_once() {
    let local = Due {
        local: true,
        updates: false,
    };
    let (mut schedule, mut clock) = started();
    clock.pass(5);
    clock.sleep(5 * 60);
    assert_eq!(tick(&mut schedule, &clock, IDLE), local);

    clock.pass(5);
    clock.head = Some("bbbb".to_owned());
    assert_eq!(tick(&mut schedule, &clock, IDLE), local);

    clock.pass(5);
    clock.system = Some(PathBuf::from("/nix/store/b-darwin-system"));
    assert_eq!(tick(&mut schedule, &clock, IDLE), local);

    clock.pass(5);
    assert_eq!(tick(&mut schedule, &clock, IDLE), IDLE);
}

#[test]
fn a_short_pause_between_ticks_is_not_a_wake() {
    let (mut schedule, mut clock) = started();
    clock.pass(5);
    clock.sleep(20);
    assert_eq!(tick(&mut schedule, &clock, IDLE), IDLE);
}

#[test]
fn a_refresh_due_while_one_runs_starts_when_it_finishes() {
    let busy = Due {
        local: true,
        updates: true,
    };
    let (mut schedule, mut clock) = started();
    clock.pass(5);
    clock.head = Some("bbbb".to_owned());
    assert_eq!(tick(&mut schedule, &clock, busy), IDLE);
    clock.pass(5);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: false
        }
    );
}

#[test]
fn check_now_refreshes_both_groups() {
    let (mut schedule, mut clock) = started();
    clock.pass(5);
    schedule.check_now();
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: true
        }
    );
}

#[test]
fn a_shortened_interval_that_is_already_overdue_triggers_the_check() {
    let (mut schedule, mut clock) = started();
    clock.pass(6 * 60);
    assert_eq!(tick(&mut schedule, &clock, IDLE), IDLE);
    schedule.set_intervals(Duration::from_secs(5 * 60), Duration::from_secs(30 * 60));
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        Due {
            local: true,
            updates: false
        },
        "the elapsed 6 minutes is overdue for 5 minutes"
    );
    schedule.set_intervals(Duration::from_secs(15 * 60), Duration::from_secs(30 * 60));
    clock.pass(5);
    assert_eq!(
        tick(&mut schedule, &clock, IDLE),
        IDLE,
        "lengthening the interval waits for the next full period"
    );
}

#[test]
fn a_shortened_updates_interval_that_is_overdue_triggers_github() {
    let mut schedule = new_schedule(5 * 60, 60 * 60);
    let clock = Clock::new();
    let mut clock = clock;
    let both = Due {
        local: true,
        updates: true,
    };
    assert_eq!(tick(&mut schedule, &clock, IDLE), both);
    // Keep local checks from getting in the way by ticking through them.
    for _ in 0..3 {
        clock.pass(5 * 60);
        let _ = tick(&mut schedule, &clock, IDLE);
    }
    clock.pass(60);
    let _ = tick(&mut schedule, &clock, IDLE);
    schedule.set_intervals(Duration::from_secs(5 * 60), Duration::from_secs(15 * 60));
    assert!(
        tick(&mut schedule, &clock, IDLE).updates,
        "the elapsed 16 minutes is overdue for the shortened 15 minute interval"
    );
}
