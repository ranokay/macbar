//! Notification rules: only transitions notify, each kind follows its setting,
//! and a transition seen during quiet hours is never replayed.

use std::collections::{BTreeMap, BTreeSet};

use crate::report::Checks;
use crate::settings::{Notify, TimeOfDay};
use crate::signals::{SESSION, Signals, count};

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
    checks: BTreeMap<u64, Checks>,
}

impl Notifier {
    pub fn new(config: Notify) -> Notifier {
        Notifier {
            config,
            failing: BTreeSet::new(),
            warning: BTreeSet::new(),
            checks: BTreeMap::new(),
        }
    }

    /// Replaces the notification rules; the observed state is kept, so a rule
    /// turned on never announces a state that already existed.
    pub fn set_config(&mut self, config: Notify) {
        self.config = config;
    }

    /// The notices to post for this reading at `at`. State always advances,
    /// even when quiet hours suppress every notice.
    pub fn observe(&mut self, signals: &Signals, at: TimeOfDay) -> Vec<Notice> {
        let mut notices = Vec::new();
        self.observe_doctor(signals, &mut notices);
        self.observe_updates(signals, &mut notices);
        if self.config.is_quiet(at) {
            return Vec::new();
        }
        notices
    }

    fn observe_doctor(&mut self, signals: &Signals, notices: &mut Vec<Notice>) {
        let failing = signals.failing();
        let warning = signals.warning();
        let new_failing: Vec<String> = failing.difference(&self.failing).cloned().collect();
        let new_warning: Vec<String> = warning
            .difference(&self.warning)
            .filter(|id| !(self.config.login_waiting && id.as_str() == SESSION))
            .cloned()
            .collect();
        let session_turned = warning.contains(SESSION) && !self.warning.contains(SESSION);
        self.failing = failing;
        self.warning = warning;

        if self.config.doctor_fails && !new_failing.is_empty() {
            notices.push(doctor_notice(
                signals,
                &new_failing,
                "macbar-problem",
                "Your Mac needs attention",
                "failed",
            ));
        }
        if self.config.doctor_warns && !new_warning.is_empty() {
            notices.push(doctor_notice(
                signals,
                &new_warning,
                "macbar-warning",
                "mac doctor reported warnings",
                "warned",
            ));
        }
        if self.config.login_waiting && session_turned {
            let body = detail(signals, SESSION)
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

fn doctor_notice(
    signals: &Signals,
    new_ids: &[String],
    notice_id: &'static str,
    title: &'static str,
    verb: &'static str,
) -> Notice {
    let body = match new_ids {
        [finding] => detail(signals, finding).unwrap_or_else(|| format!("{finding} {verb}")),
        many => format!("{} {verb}", many.join(", ")),
    };
    Notice {
        id: notice_id,
        title,
        body,
    }
}

fn detail(signals: &Signals, id: &str) -> Option<String> {
    signals
        .findings()
        .into_iter()
        .find(|row| row.id == id)
        .map(|row| format!("{id}: {}", row.detail))
}
