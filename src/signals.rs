use std::time::SystemTime;

use crate::mac::{Failure, Reading};
use crate::report::{Checks, DoctorRow, Status, Updates, Verdict};

pub const LOW_DISK_GIB: f64 = 20.0;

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

    pub fn findings(&self) -> Vec<&DoctorRow> {
        match &self.doctor {
            Some(Ok(rows)) => rows
                .iter()
                .filter(|row| row.status != Verdict::Ok)
                .collect(),
            _ => Vec::new(),
        }
    }

    pub fn failures(&self) -> Vec<&Failure> {
        let status = self.status.as_ref().and_then(|r| r.as_ref().err());
        let doctor = self.doctor.as_ref().and_then(|r| r.as_ref().err());
        let updates = self.updates.as_ref().and_then(|r| r.as_ref().err());
        [status, doctor, updates].into_iter().flatten().collect()
    }

    fn problems(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        let broken = self
            .findings()
            .iter()
            .filter(|row| matches!(row.status, Verdict::Warn | Verdict::Fail))
            .count();
        if broken > 0 {
            reasons.push(count(broken, "doctor finding", "doctor findings"));
        }
        if let Some(Ok(status)) = &self.status
            && status.free_gib < LOW_DISK_GIB
        {
            reasons.push(format!("{} GiB free", status.free_gib));
        }
        reasons
    }

    fn things_to_do(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        if let Some(Ok(status)) = &self.status
            && let Some(behind) = status.commits_behind_head.filter(|n| *n > 0)
        {
            reasons.push(format!(
                "{} on HEAD not applied",
                count(behind as usize, "commit", "commits")
            ));
        }
        if let Some(Ok(updates)) = &self.updates {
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
        let unknown = self
            .findings()
            .iter()
            .filter(|row| row.status == Verdict::Unknown)
            .count();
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
