use std::collections::BTreeMap;

use serde::Deserialize;

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Status {
    #[serde(default)]
    pub generation: Option<String>,
    pub revision: Option<String>,
    #[serde(default)]
    pub revision_dirty: bool,
    pub commits_behind_head: Option<u64>,
    pub flake_lock_age_days: Option<u64>,
    pub dirty_files: u64,
    pub free_gib: f64,
    pub nix_store: String,
    pub agents: BTreeMap<String, String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct DoctorRow {
    pub id: String,
    pub status: Verdict,
    pub detail: String,
    /// The names the row is about, when doctor lists them: the undeclared apps
    /// of `apps`, the login items of `login`.
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Ok,
    Warn,
    Fail,
    Unknown,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Updates {
    pub prs: Vec<UpdatePr>,
    pub commits_behind_main: Option<u64>,
    /// Commits on GitHub's main that the dotfiles checkout lacks; `None` from
    /// an older `mac updates` or when GitHub can't compare.
    #[serde(default)]
    pub checkout_behind_main: Option<u64>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct UpdatePr {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub checks: Checks,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Checks {
    Passing,
    Pending,
    Failing,
}
