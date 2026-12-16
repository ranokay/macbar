use std::fs;
use std::path::PathBuf;

use macbar::settings::{Declared, Preferences};
use macbar::settings_control::content;
use macbar::settings_window::App;
use macbar::store::SettingsStore;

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
    let store = SettingsStore::new(&checkout, declared).expect("valid declared settings");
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
            App::new("Terminal", "com.apple.Terminal"),
            App::new("Warp", "dev.warp.Warp-Stable"),
        ]
    );
    assert_eq!(
        content.editors,
        vec![
            App::new("VS Code", "com.microsoft.VSCode"),
            App::new("Zed", "dev.zed.Zed"),
        ]
    );
    let expected = Preferences::parse(preferences).expect("preferences fixture");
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
    assert_eq!(
        content.problem.as_deref(),
        Some("~/dotfiles/modules/home/macbar.json: the file is missing; restore it from git")
    );
    assert_eq!(content.error, None);
    assert_eq!(
        content.preferences,
        Preferences::default(),
        "the defaults stay shown"
    );
    fs::remove_dir_all(root).expect("clean up");
}
