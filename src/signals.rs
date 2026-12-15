use std::collections::BTreeSet;
use std::time::SystemTime;

use crate::mac::{Failure, Reading};
use crate::report::{Checks, DoctorRow, Status, Updates, Verdict};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    Problem,
    SomethingToDo,
    CantTell,
    AllClear,
}

impl Light {
    pub fn title(self) -> &'static str {
        match self {
            Light::Problem => "Problem",
            Light::SomethingToDo => "Something to do",
            Light::CantTell => "Can't tell",
            Light::AllClear => "All clear",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VerdictCounts {
    pub ok: usize,
    pub warn: usize,
    pub fail: usize,
    pub unknown: usize,
}

#[derive(Clone, Debug, Default)]
pub struct Signals {
    pub status: Option<Reading<Status>>,
    pub doctor: Option<Reading<Vec<DoctorRow>>>,
    pub updates: Option<Reading<Updates>>,
    pub checked_at: Option<SystemTime>,
    pub checking: bool,
}

impl Signals {
    pub fn light(&self) -> Light {
        if !self.problems().is_empty() {
            Light::Problem
        } else if !self.things_to_do().is_empty() {
            Light::SomethingToDo
        } else if !self.unknowns().is_empty() {
            Light::CantTell
        } else {
            Light::AllClear
        }
    }

    pub fn reasons(&self) -> Vec<String> {
        match self.light() {
            Light::Problem => self.problems(),
            Light::SomethingToDo => self.things_to_do(),
            Light::CantTell => self.unknowns(),
            Light::AllClear => Vec::new(),
        }
    }

    pub fn summary(&self) -> String {
        let reasons = self.reasons();
        if reasons.is_empty() {
            self.light().title().to_owned()
        } else {
            format!("{}: {}", self.light().title(), reasons.join(", "))
        }
    }

    pub fn verdict_counts(&self) -> VerdictCounts {
        let mut counts = VerdictCounts::default();
        if let Some(Ok(rows)) = &self.doctor {
            for row in rows {
                match row.status {
                    Verdict::Ok => counts.ok += 1,
                    Verdict::Warn => counts.warn += 1,
                    Verdict::Fail => counts.fail += 1,
                    Verdict::Unknown => counts.unknown += 1,
                }
            }
        }
        counts
    }

    pub fn findings(&self) -> Vec<&DoctorRow> {
        match &self.doctor {
            Some(Ok(rows)) => rows
                .iter()
                .filter(|row| row.status != Verdict::Ok)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Commits the checkout lacks from GitHub's main, when known.
    pub fn checkout_behind(&self) -> Option<u64> {
        match &self.updates {
            Some(Ok(updates)) => updates.checkout_behind_main,
            _ => None,
        }
    }

    pub fn failures(&self) -> Vec<&Failure> {
        let status = self.status.as_ref().and_then(|r| r.as_ref().err());
        let doctor = self.doctor.as_ref().and_then(|r| r.as_ref().err());
        let updates = self.updates.as_ref().and_then(|r| r.as_ref().err());
        [status, doctor, updates].into_iter().flatten().collect()
    }

    /// The doctor rows that fail: breakage, which doctor grades `fail`. Low
    /// disk is one of them, so macbar keeps no threshold of its own.
    pub fn failing(&self) -> BTreeSet<String> {
        self.rows(Verdict::Fail)
    }

    fn rows(&self, verdict: Verdict) -> BTreeSet<String> {
        self.findings()
            .iter()
            .filter(|row| row.status == verdict)
            .map(|row| row.id.clone())
            .collect()
    }

    fn problems(&self) -> Vec<String> {
        // Distinct failing ids, as the notifications count them.
        let failing = self.failing().len();
        if failing > 0 {
            vec![count(failing, "doctor failure", "doctor failures")]
        } else {
            Vec::new()
        }
    }

    fn things_to_do(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        // Settings `mac apply` changed that macOS reads only at login: doctor's
        // session row, named, since only a logout clears it.
        let counts = self.verdict_counts();
        let session_warning = self
            .findings()
            .iter()
            .any(|row| row.status == Verdict::Warn && row.id == "session");
        if session_warning {
            reasons.push("log out to finish".to_owned());
        }
        // Drift and clutter that `mac apply` or `mac clean` fixes.
        let warnings = counts.warn.saturating_sub(usize::from(session_warning));
        if warnings > 0 {
            reasons.push(count(warnings, "doctor warning", "doctor warnings"));
        }
        if let Some(Ok(status)) = &self.status
            && let Some(behind) = status.commits_behind_head.filter(|n| *n > 0)
        {
            reasons.push(format!(
                "{} on HEAD not applied",
                count(behind as usize, "commit", "commits")
            ));
        }
        if let Some(Ok(updates)) = &self.updates {
            if let Some(behind) = updates.checkout_behind_main.filter(|n| *n > 0) {
                reasons.push(format!(
                    "checkout {} behind GitHub",
                    count(behind as usize, "commit", "commits")
                ));
            }
            if let Some(behind) = updates.commits_behind_main.filter(|n| *n > 0) {
                reasons.push(format!(
                    "{} on main not applied",
                    count(behind as usize, "commit", "commits")
                ));
            }
            let passing = updates
                .prs
                .iter()
                .filter(|pr| pr.checks == Checks::Passing)
                .count();
            if passing > 0 {
                reasons.push(format!(
                    "{} passing",
                    count(passing, "update PR", "update PRs")
                ));
            }
        }
        reasons
    }

    fn unknowns(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        let unread: Vec<&str> = [
            ("status", self.status.is_some()),
            ("doctor", self.doctor.is_some()),
            ("updates", self.updates.is_some()),
        ]
        .into_iter()
        .filter_map(|(name, read)| (!read).then_some(name))
        .collect();
        if !unread.is_empty() {
            reasons.push(format!("{} not read yet", unread.join(", ")));
        }
        for failure in self.failures() {
            reasons.push(format!("mac {} failed", failure.subcommand.name()));
        }
        let unknown = self.verdict_counts().unknown;
        if unknown > 0 {
            reasons.push(format!(
                "{} unknown",
                count(unknown, "doctor check", "doctor checks")
            ));
        }
        reasons
    }
}

pub fn count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The rows failing now that were not failing at the last reading, in name
/// order: each new breakage notifies once, and a row that recovers and fails
/// again notifies again.
pub fn newly_failing(before: &BTreeSet<String>, now: &BTreeSet<String>) -> Vec<String> {
    now.difference(before).cloned().collect()
}
