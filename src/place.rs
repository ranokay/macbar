//! Where an item is declared: finding its name in a doctor row's detail or in
//! the declaring file, and the editor arguments that open that file at the line.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};

use crate::inventory::{Inventory, Origin};
use crate::settings::{Editor, EditorKind};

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

/// The arguments after the editor's command that open the declaring file, at
/// its line when one is known: `--goto FILE:LINE` for VS Code (`FILE` alone
/// without a line) and `FILE:LINE` for Zed. A path holding a colon opens
/// without a line, since the editor would read it as a line number.
pub fn editor_args(checkout: &Path, origin: &Origin, editor: &Editor) -> Option<Vec<OsString>> {
    let file = origin.file.as_deref()?;
    Some(file_args(checkout.join(file), origin.line, editor))
}

/// [`editor_args`] for a path that is already resolved, such as the settings
/// file "Edit…" opens.
pub fn file_args(path: PathBuf, line: Option<u64>, editor: &Editor) -> Vec<OsString> {
    let (target, at_line) = with_line(path.into_os_string(), line);
    if editor.kind == EditorKind::Vscode && at_line {
        vec![OsString::from("--goto"), target]
    } else {
        vec![target]
    }
}

/// Whether [`editor_args`] opens the file at a line.
pub fn opens_at_line(checkout: &Path, origin: &Origin) -> bool {
    let Some(file) = origin.file.as_deref() else {
        return false;
    };
    with_line(checkout.join(file).into_os_string(), origin.line).1
}

fn with_line(path: OsString, line: Option<u64>) -> (OsString, bool) {
    let line = line.filter(|_| !path.as_encoded_bytes().contains(&b':'));
    let Some(line) = line else {
        return (path, false);
    };
    let mut target = path;
    target.push(format!(":{line}"));
    (target, true)
}
