//! The Map window's model: everything `mac inventory --json` declares and what
//! `mac status` and `mac doctor` read from the running system, as items in
//! sections and groups, with one search across them and the doctor finding
//! that names each item. Nothing here draws (`window` does) or reads files
//! (`place` does).

use serde_json::Value;

use crate::inventory::{Inventory, Origin};
use crate::mac::Reading;
use crate::place::mentions;
use crate::report::{DoctorRow, Status, Verdict};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Status,
    Apps,
    Settings,
    Agents,
    Services,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Status,
        Section::Apps,
        Section::Settings,
        Section::Agents,
        Section::Services,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Status => "Status",
            Section::Apps => "Apps and tools",
            Section::Settings => "macOS settings",
            Section::Agents => "Agents and MCP",
            Section::Services => "Services",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Section::Status => "status",
            Section::Apps => "apps",
            Section::Settings => "settings",
            Section::Agents => "agents",
            Section::Services => "services",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Unique across every section.
    pub key: String,
    pub section: Section,
    /// The heading the item sits under: an app's source, a setting's area.
    pub group: String,
    pub title: String,
    /// A version, a setting's value, a doctor verdict.
    pub value: Option<String>,
    /// The owner from ADR 0001, for apps and agents.
    pub source: Option<String>,
    pub description: Option<String>,
    /// The comment above the declaration, or the reason an exception is allowed.
    pub why: Option<String>,
    pub facts: Vec<(&'static str, String)>,
    pub origin: Origin,
    /// The doctor row that reports a problem with this item.
    pub finding: Option<DoctorRow>,
    /// A doctor row id and the text its detail uses to name this item.
    needles: Vec<(&'static str, String)>,
    search: String,
}

impl Item {
    fn new(
        section: Section,
        key: String,
        group: impl Into<String>,
        title: impl Into<String>,
    ) -> Item {
        Item {
            key,
            section,
            group: group.into(),
            title: title.into(),
            value: None,
            source: None,
            description: None,
            why: None,
            facts: Vec::new(),
            origin: Origin::default(),
            finding: None,
            needles: Vec::new(),
            search: String::new(),
        }
    }

    /// Where the item is declared, as the detail pane shows it.
    pub fn place(&self) -> Option<String> {
        match (&self.origin.file, self.origin.line, &self.origin.via) {
            (Some(file), Some(line), _) => Some(format!("{file}:{line}")),
            (Some(file), None, _) => Some(file.clone()),
            (None, _, Some(via)) => Some(format!("added by {via}")),
            (None, _, None) => None,
        }
    }

    fn indexed(mut self) -> Item {
        let mut words = vec![self.title.as_str(), self.group.as_str()];
        words.extend(self.value.as_deref());
        words.extend(self.source.as_deref());
        words.extend(self.description.as_deref());
        words.extend(self.why.as_deref());
        words.extend(self.origin.file.as_deref());
        words.extend(self.origin.via.as_deref());
        words.extend(self.facts.iter().map(|(_, fact)| fact.as_str()));
        words.extend(self.finding.as_ref().map(|finding| finding.detail.as_str()));
        self.search = words.join("\n").to_lowercase();
        self
    }

    /// Every whitespace-separated term of `query` appears somewhere in the
    /// item, ignoring case.
    pub fn matches(&self, query: &str) -> bool {
        query
            .split_whitespace()
            .all(|term| self.search.contains(&term.to_lowercase()))
    }
}

/// Every item, in display order: sections in `Section::ALL` order, then groups,
/// then items by title.
pub fn items(
    inventory: Option<&Inventory>,
    status: Option<&Reading<Status>>,
    doctor: Option<&Reading<Vec<DoctorRow>>>,
) -> Vec<Item> {
    let rows = match doctor {
        Some(Ok(rows)) => rows.as_slice(),
        _ => &[],
    };
    let mut items = status_items(status, doctor);
    items.extend(undeclared_items(rows));
    if let Some(inventory) = inventory {
        items.extend(app_items(inventory));
        items.extend(setting_items(inventory));
        items.extend(agent_items(inventory));
    }
    items.extend(login_items(rows));
    if let Some(inventory) = inventory {
        items.extend(service_items(inventory));
    }
    if let Some(Ok(rows)) = doctor {
        for item in &mut items {
            if item.finding.is_none() {
                item.finding = finding(&item.needles, rows);
            }
        }
    }
    items.into_iter().map(Item::indexed).collect()
}

fn finding(needles: &[(&'static str, String)], rows: &[DoctorRow]) -> Option<DoctorRow> {
    rows.iter()
        .filter(|row| row.status != Verdict::Ok)
        .find(|row| {
            needles
                .iter()
                .any(|(id, needle)| row.id == *id && mentions(&row.detail, needle))
        })
        .cloned()
}

/// Single spaces within each line: nix-darwin's descriptions put two after a
/// sentence. Line breaks stay, since a first line can be a summary of its own.
fn tidy(text: &str) -> String {
    text.trim()
        .lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}

/// The apps and agents among `items` per source, most common first.
pub fn source_counts(items: &[&Item]) -> Vec<(String, usize)> {
    let mut counts: Vec<(String, usize)> = Vec::new();
    for item in items
        .iter()
        .filter(|item| matches!(item.section, Section::Apps | Section::Agents))
    {
        let Some(source) = &item.source else { continue };
        match counts.iter_mut().find(|(name, _)| name == source) {
            Some((_, count)) => *count += 1,
            None => counts.push((source.clone(), 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
}

/// What the list shows: the section's items with no query, and every item that
/// matches across all sections with one.
pub fn visible<'a>(items: &'a [Item], section: Section, query: &str) -> Vec<&'a Item> {
    if query.trim().is_empty() {
        items
            .iter()
            .filter(|item| item.section == section)
            .collect()
    } else {
        items.iter().filter(|item| item.matches(query)).collect()
    }
}

/// Consecutive items that share a section and group, as the list's headings.
pub fn grouped<'a>(items: &[&'a Item]) -> Vec<(Section, &'a str, Vec<&'a Item>)> {
    let mut groups: Vec<(Section, &str, Vec<&Item>)> = Vec::new();
    for &item in items {
        match groups.last_mut() {
            Some((section, group, members)) if *section == item.section && *group == item.group => {
                members.push(item);
            }
            _ => groups.push((item.section, item.group.as_str(), vec![item])),
        }
    }
    groups
}

fn status_items(
    status: Option<&Reading<Status>>,
    doctor: Option<&Reading<Vec<DoctorRow>>>,
) -> Vec<Item> {
    let mut items = Vec::new();
    match doctor {
        Some(Ok(rows)) => {
            for row in rows {
                let mut item = Item::new(
                    Section::Status,
                    format!("doctor:{}", row.id),
                    "Doctor",
                    &row.id,
                );
                item.value = Some(verdict(row.status).to_owned());
                item.description = Some(row.detail.clone());
                item.finding = (row.status != Verdict::Ok).then(|| row.clone());
                items.push(item);
            }
        }
        Some(Err(failure)) => {
            let mut item = Item::new(Section::Status, "doctor".to_owned(), "Doctor", "mac doctor");
            item.value = Some("failed".to_owned());
            item.finding = Some(DoctorRow {
                id: "doctor".to_owned(),
                status: Verdict::Unknown,
                detail: failure.reason.clone(),
                items: Vec::new(),
            });
            items.push(item);
        }
        None => {
            let mut item = Item::new(Section::Status, "doctor".to_owned(), "Doctor", "mac doctor");
            item.value = Some("not read yet".to_owned());
            items.push(item);
        }
    }
    let fact = |key: &str, title: &str, value: String| {
        let mut item = Item::new(Section::Status, format!("status:{key}"), "This Mac", title);
        item.value = Some(value);
        item
    };
    match status {
        Some(Ok(status)) => {
            let unknown = || "unknown".to_owned();
            items.push(fact(
                "generation",
                "Generation",
                status.generation.clone().unwrap_or_else(unknown),
            ));
            let revision = match &status.revision {
                Some(revision) if status.revision_dirty => {
                    format!("{} with uncommitted changes", short(revision))
                }
                Some(revision) => short(revision).to_owned(),
                None => "not recorded".to_owned(),
            };
            items.push(fact("revision", "Built from", revision));
            items.push(fact(
                "behind",
                "Commits on HEAD not applied",
                status
                    .commits_behind_head
                    .map_or_else(unknown, |count| count.to_string()),
            ));
            items.push(fact(
                "lock",
                "flake.lock age",
                status
                    .flake_lock_age_days
                    .map_or_else(unknown, |days| format!("{days} days")),
            ));
            items.push(fact(
                "dirty",
                "Uncommitted files",
                status.dirty_files.to_string(),
            ));
            items.push(fact(
                "free",
                "Free disk",
                format!("{} GiB", status.free_gib),
            ));
            items.push(fact("store", "Nix store", status.nix_store.clone()));
        }
        Some(Err(failure)) => {
            let mut item = fact("failed", "mac status", "failed".to_owned());
            item.finding = Some(DoctorRow {
                id: "status".to_owned(),
                status: Verdict::Unknown,
                detail: failure.reason.clone(),
                items: Vec::new(),
            });
            items.push(item);
        }
        None => items.push(fact("pending", "mac status", "not read yet".to_owned())),
    }
    items
}

/// The apps doctor found that nothing declares: no cask, App Store receipt,
/// Apple bundle or `manual-apps.nix` entry. They lead the Apps section, since
/// each one is drift to resolve.
fn undeclared_items(rows: &[DoctorRow]) -> Vec<Item> {
    let Some(row) = rows
        .iter()
        .find(|row| row.id == "apps" && row.status != Verdict::Ok)
    else {
        return Vec::new();
    };
    row.items
        .iter()
        .map(|name| {
            let mut item = Item::new(
                Section::Apps,
                format!("undeclared:{name}"),
                "Not declared",
                name,
            );
            item.why = Some(
                "No cask, App Store receipt, Apple bundle or manual-apps.nix entry accounts for it."
                    .to_owned(),
            );
            item.finding = Some(row.clone());
            item
        })
        .collect()
}

/// What macOS lets start at login or run in the background, as doctor's
/// `login` row reports it: read, never declared.
fn login_items(rows: &[DoctorRow]) -> Vec<Item> {
    let Some(row) = rows.iter().find(|row| row.id == "login") else {
        return Vec::new();
    };
    // Each name with its lowercased form, computed once for both the sort and
    // the grouping.
    let mut names: Vec<(String, &String)> = row
        .items
        .iter()
        .map(|name| (name.to_lowercase(), name))
        .collect();
    names.sort();
    // One item per name, whatever its case, titled by the first spelling in
    // byte order. Every spelling stays a needle, since the row's detail can
    // name any of them.
    let mut spellings: Vec<(String, Vec<&String>)> = Vec::new();
    for (lower, name) in names {
        match spellings.last_mut() {
            Some((last, group)) if *last == lower => group.push(name),
            _ => spellings.push((lower, vec![name])),
        }
    }
    spellings
        .into_iter()
        .map(|(_, group)| {
            let name = group[0];
            let mut item = Item::new(
                Section::Services,
                format!("login:{name}"),
                "Starts at login or in the background",
                name.as_str(),
            );
            item.why = Some("Allowed in System Settings → General → Login Items.".to_owned());
            item.needles = group
                .into_iter()
                .map(|spelling| ("login", spelling.clone()))
                .collect();
            item
        })
        .collect()
}

fn app_items(inventory: &Inventory) -> Vec<Item> {
    let mut apps: Vec<&crate::inventory::App> = inventory.apps.iter().collect();
    apps.sort_by_cached_key(|app| {
        (
            source_rank(&app.source),
            app.source.clone(),
            app.title.as_deref().unwrap_or(&app.name).to_lowercase(),
        )
    });
    apps.into_iter()
        .map(|app| {
            let id = app.id.map(|id| format!(":{id}")).unwrap_or_default();
            let title = app.title.clone().unwrap_or_else(|| app.name.clone());
            let mut item = Item::new(
                Section::Apps,
                format!("app:{}:{}{id}", app.source, app.name),
                source_title(&app.source),
                title,
            );
            item.value = app.version.clone();
            item.source = Some(app.source.clone());
            item.description = app.description.as_deref().map(tidy);
            item.origin = app.origin.clone();
            if app.title.as_ref().is_some_and(|title| *title != app.name) {
                item.facts.push(("Name", app.name.clone()));
            }
            item.facts.push(("Kind", app.kind.clone()));
            item.facts
                .extend(app.scope.clone().map(|scope| ("Scope", scope)));
            item.facts
                .extend(app.id.map(|id| ("App Store id", id.to_string())));
            item.needles = match (app.source.as_str(), app.id) {
                ("cask", _) => vec![("brew", app.name.clone())],
                ("app-store", Some(id)) => vec![("mas", format!("({id})"))],
                _ => vec![("path", format!("{}=", app.name))],
            };
            item
        })
        .collect()
}

fn setting_items(inventory: &Inventory) -> Vec<Item> {
    let mut settings: Vec<&crate::inventory::Setting> = inventory.settings.iter().collect();
    settings.sort_by_cached_key(|setting| (setting.area.clone(), setting.label.to_lowercase()));
    settings
        .into_iter()
        .map(|setting| {
            let mut item = Item::new(
                Section::Settings,
                format!("setting:{}", setting.option),
                &setting.area,
                &setting.label,
            );
            item.value = Some(shown(&setting.value));
            item.description = setting.description.as_deref().map(tidy);
            item.why = setting.why.clone();
            item.origin = setting.origin.clone();
            item.facts.push(("Option", setting.option.clone()));
            item.facts.push(("Scope", setting.scope.clone()));
            for write in &setting.writes {
                let host = if write.by_host { " (this host)" } else { "" };
                item.facts.push((
                    "Writes",
                    format!("{} {} = {}{host}", write.domain, write.key, write.value),
                ));
                item.needles
                    .push(("defaults", format!("{}.{}=", write.domain, write.key)));
            }
            item
        })
        .collect()
}

fn agent_items(inventory: &Inventory) -> Vec<Item> {
    let mut items: Vec<Item> = inventory
        .agents
        .iter()
        .map(|agent| {
            let mut item = Item::new(
                Section::Agents,
                format!("agent:{}", agent.name),
                "Agents",
                &agent.name,
            );
            item.value = agent.version.clone();
            item.source = Some(agent.source.clone());
            item.description = agent.description.as_deref().map(tidy);
            item.origin = agent.origin.clone();
            item.facts.push((
                "MCP servers",
                if agent.mcp {
                    "receives the shared servers"
                } else {
                    "none"
                }
                .to_owned(),
            ));
            item
        })
        .collect();
    items.sort_by_cached_key(|item| item.title.to_lowercase());
    let mut servers: Vec<Item> = inventory
        .mcp_servers
        .iter()
        .map(|server| {
            let mut item = Item::new(
                Section::Agents,
                format!("mcp:{}", server.name),
                "MCP servers",
                &server.name,
            );
            item.value = Some(server.transport.clone());
            item.origin = server.origin.clone();
            item.facts.push(("Agents", server.agents.join(", ")));
            item
        })
        .collect();
    servers.sort_by_cached_key(|item| item.title.to_lowercase());
    items.extend(servers);
    items
}

fn service_items(inventory: &Inventory) -> Vec<Item> {
    let mut services: Vec<&crate::inventory::Service> = inventory.services.iter().collect();
    services.sort_by_cached_key(|service| (!service.declared, service.label.clone()));
    services
        .into_iter()
        .map(|service| {
            let group = if service.declared {
                "Declared"
            } else {
                "Allowed, not declared"
            };
            let mut item = Item::new(
                Section::Services,
                format!("service:{}", service.label),
                group,
                &service.label,
            );
            item.value = service.scope.clone();
            item.why = service.reason.clone();
            item.origin = service.origin.clone();
            item
        })
        .collect()
}

/// The order of app and agent sources, as `docs/json.md` in the dotfiles lists
/// them for `mac inventory`. A source missing here sorts last, under its own
/// name, so a new one still shows.
const SOURCES: [&str; 10] = [
    "cask",
    "app-store",
    "nixpkgs",
    "llm-agents",
    "release",
    "dotfiles",
    "nix-darwin",
    "home-manager",
    "manual",
    "unknown",
];

fn source_rank(source: &str) -> usize {
    SOURCES
        .iter()
        .position(|known| *known == source)
        .unwrap_or(SOURCES.len())
}

/// The heading for an app's source.
pub fn source_title(source: &str) -> String {
    match source {
        "cask" => "Homebrew casks",
        "app-store" => "App Store",
        "release" => "Pinned releases",
        "dotfiles" => "Built in dotfiles",
        "home-manager" => "Home Manager",
        "manual" => "Installed by hand",
        "unknown" => "Unknown source",
        other => other,
    }
    .to_owned()
}

fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::Ok => "ok",
        Verdict::Warn => "warn",
        Verdict::Fail => "fail",
        Verdict::Unknown => "unknown",
    }
}

fn short(revision: &str) -> &str {
    revision.get(..12).unwrap_or(revision)
}

/// A setting's value as written: strings without quotes, everything else as JSON.
fn shown(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}
