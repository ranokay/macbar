//! Notification rules: only transitions notify, each kind follows its setting,
//! and a transition seen during quiet hours is never replayed.

use std::collections::{BTreeMap, BTreeSet};

use crate::report::{Checks, Verdict};
use crate::settings::{Notify, TimeOfDay};
use crate::signals::{Signals, count};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub id: &'static str,
    pub title: &'static str,
    pub body: String,
}

pub struct Notifier {
    config: Notify,
    failing: BTreeSet<String>,
    warning: BTreeSet<String>,
    session_warning: bool,
    checks: BTreeMap<u64, Checks>,
}

impl Notifier {
    pub fn new(config: Notify) -> Notifier {
        Notifier {
            config,
            failing: BTreeSet::new(),
            warning: BTreeSet::new(),
            session_warning: false,
            checks: BTreeMap::new(),
        }
    }

    /// The notices to post for this reading at `local`. State always advances,
    /// even when quiet hours suppress every notice.
    pub fn observe(&mut self, signals: &Signals, local: TimeOfDay) -> Vec<Notice> {
        let mut notices = Vec::new();
        self.observe_doctor(signals, &mut notices);
        self.observe_updates(signals, &mut notices);
        if self
            .config
            .quiet_hours
            .is_some_and(|quiet| quiet.contains(local))
        {
            return Vec::new();
        }
        notices
    }

    fn observe_doctor(&mut self, signals: &Signals, notices: &mut Vec<Notice>) {
        let failing = signals.failing();
        let warning: BTreeSet<String> = signals
            .findings()
            .into_iter()
            .filter(|row| row.status == Verdict::Warn)
            .map(|row| row.id.clone())
            .collect();
        let new_failing: Vec<String> = failing.difference(&self.failing).cloned().collect();
        // The login-waiting rule owns the session row; a generic warning would
        // only duplicate it.
        let new_warning: Vec<String> = warning
            .difference(&self.warning)
            .filter(|id| id.as_str() != "session")
            .cloned()
            .collect();
        let session_warning = warning.contains("session");
        let session_turned = session_warning && !self.session_warning;
        self.failing = failing;
        self.warning = warning;
        self.session_warning = session_warning;

        if self.config.doctor_fails && !new_failing.is_empty() {
            let body = match new_failing.as_slice() {
                [id] => detail(signals, id).unwrap_or_else(|| format!("{id} failed")),
                many => format!("{} failed", many.join(", ")),
            };
            notices.push(Notice {
                id: "macbar-problem",
                title: "Your Mac needs attention",
                body,
            });
        }
        if self.config.doctor_warns && !new_warning.is_empty() {
            let body = match new_warning.as_slice() {
                [id] => detail(signals, id).unwrap_or_else(|| format!("{id} warned")),
                many => format!("{} warned", many.join(", ")),
            };
            notices.push(Notice {
                id: "macbar-warning",
                title: "mac doctor reported warnings",
                body,
            });
        }
        if self.config.login_waiting && session_turned {
            let body = detail(signals, "session")
                .unwrap_or_else(|| "A setting waits for a logout and login.".to_owned());
            notices.push(Notice {
                id: "macbar-login",
                title: "Log out to finish",
                body,
            });
        }
    }

    fn observe_updates(&mut self, signals: &Signals, notices: &mut Vec<Notice>) {
        let Some(Ok(updates)) = &signals.updates else {
            return;
        };
        let mut seen = BTreeMap::new();
        let mut passing = Vec::new();
        for pr in &updates.prs {
            if pr.checks == Checks::Passing
                && self
                    .checks
                    .get(&pr.number)
                    .is_some_and(|previous| *previous != Checks::Passing)
            {
                passing.push(pr);
            }
            seen.insert(pr.number, pr.checks);
        }
        self.checks = seen;
        if !self.config.update_passing || passing.is_empty() {
            return;
        }
        let body = match passing.as_slice() {
            [pr] => format!("#{} {} passed its checks", pr.number, pr.title),
            many => {
                let numbers: Vec<String> =
                    many.iter().map(|pr| format!("#{}", pr.number)).collect();
                format!(
                    "{} passed their checks: {}",
                    count(many.len(), "update PR", "update PRs"),
                    numbers.join(", ")
                )
            }
        };
        notices.push(Notice {
            id: "macbar-update",
            title: "Update PR checks passed",
            body,
        });
    }
}

fn detail(signals: &Signals, id: &str) -> Option<String> {
    signals
        .findings()
        .into_iter()
        .find(|row| row.id == id)
        .map(|row| format!("{id}: {}", row.detail))
}
