use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use macbar::settings::{Declared, Preferences};
use macbar::settings_control::content;
use macbar::settings_window::App;
use macbar::store::SettingsStore;
use serde_json::Value;

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("content-{name}"));
    if dir.exists() {
        fs::remove_dir_all(&dir).expect("clear scratch");
    }
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn store_with(name: &str, preferences: Option<&str>) -> (PathBuf, SettingsStore) {
    let root = scratch(name);
    let checkout = root.join("dotfiles");
    let preferences_path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(preferences_path.parent().expect("parent")).expect("preferences dir");
    if let Some(text) = preferences {
        fs::write(&preferences_path, text).expect("preferences");
    }
    let declared =
        Declared::parse(include_str!("settings/declared.json")).expect("declared fixture");
    let store = SettingsStore::new(checkout, declared).expect("valid declared settings");
    (root, store)
}

#[test]
fn content_lists_names_in_order_the_tilde_path_problem_and_error() {
    let preferences = include_str!("settings/preferences.json");
    let (root, store) = store_with("valid", Some(preferences));
    let content = content(&store, Some("an error".to_owned()), Some(&root));
    assert_eq!(
        content.terminals,
        vec![
            App {
                name: "Terminal".to_owned(),
                bundle_id: "com.apple.Terminal".to_owned(),
            },
            App {
                name: "Warp".to_owned(),
                bundle_id: "dev.warp.Warp-Stable".to_owned(),
            },
        ]
    );
    assert_eq!(
        content.editors,
        vec![
            App {
                name: "VS Code".to_owned(),
                bundle_id: "com.microsoft.VSCode".to_owned(),
            },
            App {
                name: "Zed".to_owned(),
                bundle_id: "dev.zed.Zed".to_owned(),
            },
        ]
    );
    let expected: Value = serde_json::from_str(preferences).expect("preferences fixture");
    assert_eq!(content.preferences, expected);
    assert_eq!(content.file, "~/dotfiles/modules/home/macbar.json");
    assert_eq!(content.problem, None);
    assert_eq!(content.error.as_deref(), Some("an error"));
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn content_names_a_missing_file_as_the_problem() {
    let (root, store) = store_with("missing", None);
    let content = content(&store, None, Some(&root));
    let problem = content.problem.expect("missing file problem");
    assert!(problem.contains("macbar.json"), "{problem}");
    assert!(problem.contains("does not exist"), "{problem}");
    assert_eq!(content.error, None);
    assert_eq!(
        content.preferences,
        Preferences::default().to_value(),
        "the defaults stay shown"
    );
    assert_eq!(
        content.terminals.first().map(|app| app.name.as_str()),
        Some("Terminal")
    );
    assert_eq!(
        content.editors.last().map(|app| app.name.as_str()),
        Some("Zed")
    );
    let names: BTreeMap<_, _> = content
        .terminals
        .iter()
        .map(|app| (app.name.as_str(), app.bundle_id.as_str()))
        .collect();
    assert_eq!(names["Warp"], "dev.warp.Warp-Stable");
    fs::remove_dir_all(root).expect("clean up");
}
