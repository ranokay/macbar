use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

pub const LOCAL_EVERY: Duration = Duration::from_secs(15 * 60);
pub const UPDATES_EVERY: Duration = Duration::from_secs(30 * 60);
const SLEEP_GAP: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub wall: SystemTime,
    /// `Instant` stops while the Mac sleeps (CLOCK_UPTIME_RAW on macOS,
    /// https://doc.rust-lang.org/std/time/struct.Instant.html#underlying-system-calls),
    /// so the wall clock pulling ahead of it means the Mac woke up.
    pub awake: Instant,
    pub system: Option<PathBuf>,
    pub head: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Due {
    pub local: bool,
    pub updates: bool,
}

#[derive(Debug, Default)]
pub struct Schedule {
    previous: Option<Observation>,
    local_at: Option<SystemTime>,
    updates_at: Option<SystemTime>,
    pending: Due,
}

impl Schedule {
    pub fn observe(&mut self, now: Observation) {
        if let Some(before) = &self.previous {
            let wall = now.wall.duration_since(before.wall).unwrap_or_default();
            let awake = now.awake.duration_since(before.awake);
            let woke = wall.saturating_sub(awake) > SLEEP_GAP;
            if woke || now.system != before.system || now.head != before.head {
                self.pending.local = true;
            }
        }
        if elapsed(self.local_at, now.wall, LOCAL_EVERY) {
            self.pending.local = true;
        }
        if elapsed(self.updates_at, now.wall, UPDATES_EVERY) {
            self.pending.updates = true;
        }
        self.previous = Some(now);
    }

    pub fn check_now(&mut self) {
        self.pending = Due {
            local: true,
            updates: true,
        };
    }

    pub fn start(&mut self, running: Due, at: SystemTime) -> Due {
        let start = Due {
            local: self.pending.local && !running.local,
            updates: self.pending.updates && !running.updates,
        };
        if start.local {
            self.pending.local = false;
            self.local_at = Some(at);
        }
        if start.updates {
            self.pending.updates = false;
            self.updates_at = Some(at);
        }
        start
    }
}

fn elapsed(since: Option<SystemTime>, now: SystemTime, every: Duration) -> bool {
    match since {
        None => true,
        Some(since) => now.duration_since(since).map_or(true, |age| age >= every),
    }
}
