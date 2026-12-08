//! Where an item is declared: finding its name in a doctor row's detail or in
//! the declaring file, and the `code` arguments that open that file at the line.

use std::collections::HashMap;
use std::ffi::OsString;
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
/// by searching that file in the checkout for the item's name. A line the
/// inventory gives is kept: it comes from the evaluated option's position.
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

/// The arguments to VS Code's `code` that open the declaring file, at its line
/// when one is known: `--goto FILE:LINE`, or just `FILE`. `--goto` reads a
/// colon as the start of a line number, so a path holding one opens without.
pub fn code_args(checkout: &Path, origin: &Origin) -> Option<Vec<OsString>> {
    let path = checkout.join(origin.file.as_deref()?).into_os_string();
    let line = origin
        .line
        .filter(|_| !path.as_encoded_bytes().contains(&b':'));
    let Some(line) = line else {
        return Some(vec![path]);
    };
    let mut target = path;
    target.push(format!(":{line}"));
    Some(vec![OsString::from("--goto"), target])
}
