//! Where an item is declared: finding its name in a doctor row's detail or in
//! the declaring file, and the link that opens that file at the line.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::inventory::{Inventory, Origin};

/// Whether `text` holds `needle` as a whole name: no name character touches a
/// side of it that is itself a name character, so `zed` is not found in
/// `zed-preview`.
pub fn mentions(text: &str, needle: &str) -> bool {
    let name = |c: char| c.is_alphanumeric() || matches!(c, '-' | '@' | '+');
    if needle.is_empty() {
        return false;
    }
    let start = needle.starts_with(name);
    let end = needle.ends_with(name);
    text.match_indices(needle).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + needle.len()..].chars().next();
        !(start && before.is_some_and(name)) && !(end && after.is_some_and(name))
    })
}

/// The first line, from 1, that names `needle` outside a `#` comment.
pub fn locate(text: &str, needle: &str) -> Option<u64> {
    text.lines()
        .position(|line| mentions(line.split('#').next().unwrap_or(""), needle))
        .and_then(|index| u64::try_from(index + 1).ok())
}

/// Fills in the line of every item the inventory names a file but no line for,
/// by searching that file in the checkout for the item's name.
pub fn resolve_lines(inventory: &mut Inventory, checkout: &Path) {
    let mut files: HashMap<String, Option<String>> = HashMap::new();
    let mut resolve = |origin: &mut Origin, needle: &str| {
        let Some(file) = origin.file.as_deref().filter(|_| origin.line.is_none()) else {
            return;
        };
        let text = files
            .entry(file.to_owned())
            .or_insert_with(|| fs::read_to_string(checkout.join(file)).ok());
        origin.line = text.as_deref().and_then(|text| locate(text, needle));
    };
    for app in &mut inventory.apps {
        resolve(&mut app.origin, &app.name);
    }
    for agent in &mut inventory.agents {
        resolve(&mut agent.origin, &agent.name);
    }
    for server in &mut inventory.mcp_servers {
        resolve(&mut server.origin, &server.name);
    }
    for service in &mut inventory.services {
        resolve(&mut service.origin, &service.label);
    }
}

/// The link that opens the declaring file at its line in VS Code. `code
/// --goto` would need VS Code's CLI on PATH, which the dotfiles leave out.
pub fn editor_link(checkout: &Path, origin: &Origin) -> Option<String> {
    let file = origin.file.as_deref()?;
    let path = checkout.join(file);
    let mut link = String::from("vscode://file");
    for byte in path.to_string_lossy().bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~".contains(&byte) {
            link.push(char::from(byte));
        } else {
            link.push_str(&format!("%{byte:02X}"));
        }
    }
    link.push_str(&format!(":{}", origin.line.unwrap_or(1)));
    Some(link)
}
