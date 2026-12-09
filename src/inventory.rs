//! `mac inventory --json`, the map of everything the configuration declares:
//! https://github.com/ranokay/dotfiles/blob/main/docs/json.md#inventory

use serde::Deserialize;
use serde_json::Value;

/// The inventory `version` this reader understands; another one changed a
/// field's meaning.
pub const VERSION: u64 = 1;

#[derive(Clone, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub version: u64,
    pub apps: Vec<App>,
    pub settings: Vec<Setting>,
    pub agents: Vec<Agent>,
    pub mcp_servers: Vec<McpServer>,
    pub services: Vec<Service>,
}

/// Where an item is declared: a file of the repository and its line, or the
/// flake input whose module adds it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
pub struct Origin {
    #[serde(default)]
    pub file: Option<String>,
    #[serde(default)]
    pub line: Option<u64>,
    #[serde(default)]
    pub via: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct App {
    pub name: String,
    pub title: Option<String>,
    pub id: Option<u64>,
    pub kind: String,
    pub source: String,
    pub scope: Option<String>,
    pub version: Option<String>,
    pub description: Option<String>,
    #[serde(flatten)]
    pub origin: Origin,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Setting {
    pub option: String,
    pub scope: String,
    pub area: String,
    pub label: String,
    pub description: Option<String>,
    pub value: Value,
    pub writes: Vec<Write>,
    pub why: Option<String>,
    #[serde(flatten)]
    pub origin: Origin,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Write {
    pub domain: String,
    pub key: String,
    pub value: String,
    pub by_host: bool,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Agent {
    pub name: String,
    pub version: Option<String>,
    pub source: String,
    pub description: Option<String>,
    pub mcp: bool,
    #[serde(flatten)]
    pub origin: Origin,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct McpServer {
    pub name: String,
    pub transport: String,
    pub agents: Vec<String>,
    #[serde(flatten)]
    pub origin: Origin,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Service {
    pub label: String,
    pub scope: Option<String>,
    pub declared: bool,
    pub reason: Option<String>,
    #[serde(flatten)]
    pub origin: Origin,
}
