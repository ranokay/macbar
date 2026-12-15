//! Every fixture that stands for `mac <command> --json` output must match the
//! dotfiles schema for that command, copied into tests/schemas by
//! scripts/refresh-schemas, so a fixture cannot drift from the real contract.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

const EXEMPT: &[(&str, &str)] = &[(
    "tests/fixtures/settings.json",
    "macbar's own settings file, not `mac … --json` output",
)];

fn command_for(file_name: &str) -> Option<&'static str> {
    match file_name {
        "status.json" => Some("status"),
        "doctor.json" | "doctor-extra.json" => Some("doctor"),
        "updates.json" => Some("updates"),
        "inventory.json" => Some("inventory"),
        _ => None,
    }
}

fn collect_json(dir: &Path, base: &Path, files: &mut Vec<(String, PathBuf)>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|err| panic!("{}: {err}", dir.display())) {
        let path = entry
            .unwrap_or_else(|err| panic!("{}: {err}", dir.display()))
            .path();
        if path.is_dir() {
            collect_json(&path, base, files);
        } else if path.extension().is_some_and(|ext| ext == "json") {
            let relative = path
                .strip_prefix(base)
                .expect("fixture is under the repository root")
                .to_string_lossy()
                .into_owned();
            files.push((relative, path));
        }
    }
}

/// The copied schema for `command`, compiled once per test run.
fn validator(root: &Path, command: &str) -> jsonschema::Validator {
    let schema_path = root.join(format!("tests/schemas/{command}.schema.json"));
    let schema_text = fs::read_to_string(&schema_path)
        .unwrap_or_else(|err| panic!("{}: {err}", schema_path.display()));
    let schema: Value = serde_json::from_str(&schema_text)
        .unwrap_or_else(|err| panic!("{}: {err}", schema_path.display()));
    jsonschema::validator_for(&schema)
        .unwrap_or_else(|err| panic!("{}: {err}", schema_path.display()))
}

#[test]
fn the_schemas_record_the_dotfiles_commit_they_came_from() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = fs::read_to_string(root.join("tests/schemas/SOURCE"))
        .expect("tests/schemas/SOURCE, written by scripts/refresh-schemas");
    let sha = source.trim_end_matches('\n');
    assert!(
        sha.len() == 40 && sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')),
        "tests/schemas/SOURCE must hold one full commit sha, got {source:?}"
    );
}

#[test]
fn every_fixture_matches_its_mac_schema() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let fixtures = root.join("tests/fixtures");
    let mut files = Vec::new();
    collect_json(&fixtures, root, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut validators = HashMap::new();
    let mut failures = Vec::new();
    let mut seen_exempt = Vec::new();
    for (relative, path) in files {
        if let Some((name, reason)) = EXEMPT.iter().find(|(name, _)| *name == relative) {
            assert!(!reason.is_empty(), "{name}: say why it is exempt");
            seen_exempt.push(*name);
            continue;
        }

        let Some(file_name) = Path::new(&relative)
            .file_name()
            .and_then(|name| name.to_str())
        else {
            failures.push(format!("{relative}: unrecognised JSON fixture"));
            continue;
        };
        let Some(command) = command_for(file_name) else {
            failures.push(format!(
                "{relative}: unrecognised JSON fixture; map it to a mac command or list it as exempt"
            ));
            continue;
        };

        let validator = validators
            .entry(command)
            .or_insert_with(|| validator(root, command));

        let text = fs::read_to_string(&path).unwrap_or_else(|err| panic!("{relative}: {err}"));
        let instance: Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(err) => {
                failures.push(format!("{relative}: invalid JSON: {err}"));
                continue;
            }
        };

        for error in validator.iter_errors(&instance) {
            let instance_path = error.instance_path().to_string();
            let instance_path = if instance_path.is_empty() {
                "$".to_owned()
            } else {
                instance_path
            };
            failures.push(format!("{relative}: {instance_path}: {error}"));
        }
    }

    for (name, _) in EXEMPT {
        if !seen_exempt.contains(name) {
            failures.push(format!(
                "{name}: exempt fixture is missing; remove its exemption"
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "fixture schema mismatches:\n{}",
        failures.join("\n")
    );
}
