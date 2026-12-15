//! Every workaround ID the code cites (WA-NNN) has its entry in
//! docs/workarounds.md, every entry there is cited, no ID has two entries,
//! and every entry names its kind, how it is checked and when it was last
//! reviewed.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// What the code is: everything that can carry a citation.
const CODE: &[&str] = &[
    "src",
    "scripts",
    "bundle",
    "examples",
    "build.rs",
    "Cargo.toml",
    "hk.pkl",
    "mise.toml",
    ".github",
];

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// Every `WA-` followed by three digits in `text`.
fn ids(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    (0..bytes.len().saturating_sub(5))
        .filter(|&i| {
            bytes[i..].starts_with(b"WA-") && bytes[i + 3..i + 6].iter().all(u8::is_ascii_digit)
        })
        .map(|i| text[i..i + 6].to_owned())
        .collect()
}

fn cited(path: &Path, found: &mut BTreeSet<String>) {
    if path.is_dir() {
        for entry in fs::read_dir(path).expect("read a code directory") {
            cited(&entry.expect("a directory entry").path(), found);
        }
    } else if let Ok(text) = fs::read_to_string(path) {
        found.extend(ids(&text));
    }
}

struct Entry {
    id: String,
    kind: Option<String>,
    check: Option<String>,
    reviewed: Option<String>,
}

fn entries(doc: &str) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    for line in doc.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            if let Some(id) = ids(rest).first().filter(|id| rest.starts_with(id.as_str())) {
                entries.push(Entry {
                    id: id.clone(),
                    kind: None,
                    check: None,
                    reviewed: None,
                });
            }
            continue;
        }
        let Some(entry) = entries.last_mut() else {
            continue;
        };
        let field = |name: &str| {
            line.strip_prefix(&format!("- **{name}:** "))
                .map(str::to_owned)
        };
        entry.kind = entry.kind.take().or_else(|| field("Kind"));
        entry.check = entry.check.take().or_else(|| field("Check"));
        entry.reviewed = entry.reviewed.take().or_else(|| field("Reviewed"));
    }
    entries
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

#[test]
fn every_workaround_is_registered_cited_and_checked() {
    let root = root();
    let doc = fs::read_to_string(root.join("docs/workarounds.md")).expect("docs/workarounds.md");
    let entries = entries(&doc);
    assert!(
        !entries.is_empty(),
        "docs/workarounds.md lists no WA-NNN entry"
    );

    let mut listed = BTreeSet::new();
    for entry in &entries {
        assert!(
            listed.insert(entry.id.clone()),
            "{} is listed twice",
            entry.id
        );
        let kind = entry.kind.as_deref();
        assert!(
            matches!(kind, Some("defect" | "gap" | "requirement")),
            "{} has no Kind of defect, gap or requirement",
            entry.id
        );
        match entry.check.as_deref() {
            Some("review") => {}
            Some(check) if check.starts_with("script ") => {
                let script = &check["script ".len()..];
                assert!(
                    root.join(script).is_file(),
                    "{} names {script}, which is missing",
                    entry.id
                );
            }
            _ => panic!("{} has no Check of script <path> or review", entry.id),
        }
        assert!(
            entry.reviewed.as_deref().is_some_and(is_date),
            "{} has no Reviewed date (YYYY-MM-DD)",
            entry.id
        );
    }

    let mut found = BTreeSet::new();
    for path in CODE {
        let path = root.join(path);
        assert!(path.exists(), "{} is missing", path.display());
        cited(&path, &mut found);
    }
    let unknown: Vec<_> = found.difference(&listed).collect();
    assert!(
        unknown.is_empty(),
        "cited but missing from docs/workarounds.md: {unknown:?}"
    );
    let uncited: Vec<_> = listed.difference(&found).collect();
    assert!(
        uncited.is_empty(),
        "in docs/workarounds.md but cited nowhere: {uncited:?}"
    );
}
