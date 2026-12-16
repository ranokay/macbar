use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::thread;

use macbar::settings::{Declared, GithubMinutes, IconStyle, MacMinutes, Preferences, RelativePath};
use macbar::store::SettingsStore;
use serde_json::{Value, json};

fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("store-{name}"));
    if dir.exists() {
        fs::create_dir_all(&dir).ok();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).ok();
        for entry in fs::read_dir(&dir).expect("read scratch") {
            let path = entry.expect("entry").path();
            if path.is_dir() && !path.is_symlink() {
                fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).ok();
            }
        }
        fs::remove_dir_all(&dir).expect("clear scratch");
    }
    fs::create_dir_all(&dir).expect("scratch");
    dir
}

fn declared() -> Declared {
    Declared::parse(include_str!("settings/declared.json")).expect("declared fixture")
}

fn declared_at(preferences: &str) -> Declared {
    let mut declared = declared();
    declared.preferences =
        RelativePath::try_from(PathBuf::from(preferences)).expect("relative preferences path");
    declared
}

fn problem_of(store: &SettingsStore) -> Option<String> {
    store.state().1
}

fn fixture() -> &'static str {
    include_str!("settings/preferences.json")
}

fn changed_preferences() -> String {
    let mut value: Value = serde_json::from_str(fixture()).expect("preferences fixture");
    value["icon"] = json!("colour");
    value["checks"]["mac_minutes"] = json!(5);
    value["checks"]["github_minutes"] = json!(60);
    value["terminal"] = json!("Terminal");
    value["editor"] = json!("Zed");
    value["notify"]["click_opens"] = json!("menu");
    value["notify"]["quiet_hours"] = json!({
        "enabled": true,
        "from": "23:00",
        "to": "07:00",
    });
    value.to_string()
}

/// Edits what the store holds now, as a window that is up to date does.
fn apply(store: &SettingsStore, to: &str) -> Result<(), String> {
    store.apply(store.current().preferences(), Preferences::parse(to)?)
}

fn checkout_with_preferences(name: &str, preferences: &str) -> (PathBuf, PathBuf, SettingsStore) {
    let root = scratch(name);
    let checkout = root.join("dotfiles");
    let path = checkout.join(preferences);
    fs::create_dir_all(path.parent().expect("parent")).expect("checkout");
    fs::write(&path, fixture()).expect("preferences");
    let store = SettingsStore::new(&checkout, declared()).expect("store");
    (root, checkout, store)
}

#[test]
fn startup_reread_and_change_on_disk() {
    let (root, checkout, store) = checkout_with_preferences("reread", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    assert_eq!(problem_of(&store), None);
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Fifteen
    );
    assert!(!store.reread(), "nothing changed yet");
    fs::write(&path, fixture()).expect("rewrite same content");
    assert!(
        !store.reread(),
        "same content with a new mtime is not a change"
    );

    fs::write(&path, changed_preferences()).expect("changed preferences");
    assert!(store.reread(), "content changed");
    let settings = store.current();
    assert_eq!(settings.preferences().icon, IconStyle::Colour);
    assert_eq!(settings.preferences().checks.mac_minutes, MacMinutes::Five);
    assert_eq!(
        settings.preferences().checks.github_minutes,
        GithubMinutes::Sixty
    );
    assert_eq!(settings.terminal_name(), "Terminal");
    assert_eq!(settings.editor_name(), "Zed");
    assert_eq!(problem_of(&store), None);
    assert!(!store.reread(), "the new content was already read");
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn a_missing_file_is_a_problem_until_it_appears() {
    let root = scratch("missing");
    let checkout = root.join("dotfiles");
    fs::create_dir_all(&checkout).expect("checkout");
    let store = SettingsStore::new(&checkout, declared()).expect("store");
    let problem = problem_of(&store).expect("missing preferences problem");
    assert!(problem.contains("missing"), "{problem}");
    assert_eq!(
        store.current().preferences().to_json().as_deref(),
        Ok(fixture()),
        "defaults are published at start"
    );

    let error =
        apply(&store, &changed_preferences()).expect_err("cannot apply while the file is missing");
    assert!(error.contains("missing"), "{error}");
    assert!(!checkout.join("modules/home/macbar.json").exists());

    let path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("preferences dir");
    fs::write(&path, changed_preferences()).expect("preferences");
    assert!(store.reread(), "the file appeared");
    assert_eq!(problem_of(&store), None);
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Five
    );

    fs::remove_file(&path).expect("remove preferences");
    assert!(store.reread(), "the file disappeared");
    let problem = problem_of(&store).expect("missing problem");
    assert!(problem.contains("missing"), "{problem}");
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Five,
        "the last values stay published"
    );
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn an_invalid_file_keeps_the_last_values_until_it_is_fixed() {
    let (root, checkout, store) = checkout_with_preferences("invalid", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    fs::write(
        &path,
        fixture().replace("\"mac_minutes\": 15", "\"mac_minutes\": 10"),
    )
    .expect("invalid preferences");
    assert!(store.reread(), "invalid content is still a change");
    let problem = problem_of(&store).expect("invalid preferences problem");
    assert!(problem.contains("checks.mac_minutes"), "{problem}");
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Fifteen,
        "the last good values stay published"
    );
    assert!(
        !store.reread(),
        "the same invalid content is not a new change"
    );

    fs::write(
        &path,
        fixture().replace("\"mac_minutes\": 15", "\"mac_minutes\": 5"),
    )
    .expect("fixed preferences");
    assert!(store.reread(), "fixed content is a change");
    assert_eq!(problem_of(&store), None);
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Five
    );

    fs::write(
        &path,
        fixture().replace("\"terminal\": \"Warp\"", "\"terminal\": \"iTerm\""),
    )
    .expect("unknown terminal");
    assert!(store.reread());
    let problem = problem_of(&store).expect("unknown terminal problem");
    assert!(problem.contains("terminal"), "{problem}");
    assert!(problem.contains("iTerm"), "{problem}");
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Five
    );
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn a_new_store_with_an_invalid_file_publishes_defaults_and_then_fixes() {
    let root = scratch("invalid-start");
    let checkout = root.join("dotfiles");
    let path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("preferences dir");
    fs::write(&path, "{}").expect("invalid preferences");
    let store = SettingsStore::new(&checkout, declared()).expect("store");
    let problem = problem_of(&store).expect("problem at start");
    assert!(problem.contains("missing field"), "{problem}");
    assert_eq!(
        store.current().preferences().to_json().as_deref(),
        Ok(fixture())
    );
    fs::write(&path, fixture()).expect("valid preferences");
    assert!(store.reread());
    assert_eq!(problem_of(&store), None);
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn apply_writes_the_exact_layout_and_keeps_permissions_and_no_temp_file() {
    let root = scratch("apply");
    let checkout = root.join("dotfiles");
    let path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("preferences dir");
    let compact: Value = serde_json::from_str(fixture()).expect("fixture value");
    fs::write(&path, compact.to_string()).expect("compact preferences");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).expect("permissions");
    let store = SettingsStore::new(&checkout, declared()).expect("store");
    assert_eq!(problem_of(&store), None);

    assert!(
        apply(&store, fixture()).is_ok(),
        "an edit equal to current preferences succeeds"
    );
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        compact.to_string(),
        "an unchanged edit writes nothing"
    );

    let changed = changed_preferences();
    let expected = Preferences::parse(&changed)
        .expect("changed preferences")
        .to_json()
        .expect("json");
    apply(&store, &changed).expect("apply changed preferences");
    assert_eq!(fs::read_to_string(&path).expect("read"), expected);
    assert!(expected.ends_with("}\n"));
    let mode = fs::metadata(&path).expect("metadata").permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the file's permissions are kept");
    let entries: Vec<String> = fs::read_dir(path.parent().expect("parent"))
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(entries, vec!["macbar.json"], "no temporary file is left");
    assert_eq!(store.current().preferences().icon, IconStyle::Colour);
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn apply_refuses_invalid_documents_and_unknown_names_without_writing() {
    let (root, checkout, store) =
        checkout_with_preferences("invalid-edit", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    let before = fs::read_to_string(&path).expect("read");
    let error = apply(
        &store,
        &fixture().replace("\"mac_minutes\": 15", "\"mac_minutes\": 10"),
    )
    .expect_err("invalid edit");
    assert!(error.contains("checks.mac_minutes"), "{error}");
    let error = apply(
        &store,
        &fixture().replace("\"terminal\": \"Warp\"", "\"terminal\": \"iTerm\""),
    )
    .expect_err("unknown terminal");
    assert!(error.contains("terminal"), "{error}");
    assert!(error.contains("iTerm"), "{error}");
    assert_eq!(fs::read_to_string(&path).expect("read"), before);
    assert_eq!(
        store.current().preferences().to_json().as_deref(),
        Ok(fixture())
    );
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn an_external_edit_race_is_reread_and_never_overwritten() {
    let (root, checkout, store) = checkout_with_preferences("race", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    let external = fixture()
        .replace("\"icon\": \"template\"", "\"icon\": \"colour\"")
        .replace("\"mac_minutes\": 15", "\"mac_minutes\": 30");
    fs::write(&path, &external).expect("external edit");

    let edit = changed_preferences();
    let error = apply(&store, &edit).expect_err("external change race");
    assert!(error.contains("had changed"), "{error}");
    assert!(error.contains("Try again"), "{error}");
    assert_eq!(
        fs::read_to_string(&path).expect("read"),
        external,
        "the external file was not overwritten"
    );
    let settings = store.current();
    assert_eq!(settings.preferences().icon, IconStyle::Colour);
    assert_eq!(
        settings.preferences().checks.mac_minutes,
        MacMinutes::Thirty,
        "the external values were published"
    );
    assert_eq!(problem_of(&store), None);

    apply(&store, &edit).expect("trying again saves the edit");
    let expected = Preferences::parse(&edit)
        .expect("edit")
        .to_json()
        .expect("json");
    assert_eq!(fs::read_to_string(&path).expect("read"), expected);
    assert_eq!(store.current().preferences().icon, IconStyle::Colour);
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Five
    );
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn an_edit_of_settings_shown_before_they_changed_is_refused() {
    let (root, checkout, store) = checkout_with_preferences("stale", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    let external = fixture().replace("\"terminal\": \"Warp\"", "\"terminal\": \"Terminal\"");
    fs::write(&path, &external).expect("external edit");
    assert!(store.reread());

    // The window has not been brought up to date yet.
    let icon = fixture().replace("\"icon\": \"template\"", "\"icon\": \"colour\"");
    let shown = Preferences::parse(fixture()).expect("what the window shows");
    let icon = Preferences::parse(&icon).expect("an edit of it");
    let error = store.apply(&shown, icon).expect_err("a stale edit");
    assert!(error.contains("Try again"), "{error}");
    assert_eq!(fs::read_to_string(&path).expect("read"), external);
    assert_eq!(store.current().terminal_name(), "Terminal");
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn apply_refuses_to_replace_a_file_it_could_not_read() {
    let root = scratch("problem-edit");
    let checkout = root.join("dotfiles");
    let path = checkout.join("modules/home/macbar.json");
    fs::create_dir_all(path.parent().expect("parent")).expect("preferences dir");
    let invalid = "{}";
    fs::write(&path, invalid).expect("invalid preferences");
    let store = SettingsStore::new(&checkout, declared()).expect("store");
    let problem = problem_of(&store).expect("problem");
    let error = apply(&store, &changed_preferences()).expect_err("refused");
    assert!(error.contains(&problem), "{error}");
    assert_eq!(fs::read_to_string(&path).expect("read"), invalid);
    assert_eq!(
        store.current().preferences().to_json().as_deref(),
        Ok(fixture())
    );
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn a_write_failure_in_an_unwritable_directory_keeps_the_old_settings() {
    let root = scratch("unwritable");
    let checkout = root.join("dotfiles");
    fs::create_dir_all(&checkout).expect("checkout");
    let path = checkout.join("prefs.json");
    fs::write(&path, fixture()).expect("preferences");
    let store = SettingsStore::new(&checkout, declared_at("prefs.json")).expect("store");
    assert_eq!(problem_of(&store), None);
    fs::set_permissions(&checkout, fs::Permissions::from_mode(0o555)).expect("read-only dir");

    let result = apply(&store, &changed_preferences());
    let entries: Vec<String> = fs::read_dir(&checkout)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    fs::set_permissions(&checkout, fs::Permissions::from_mode(0o755)).expect("restore dir");

    assert!(result.is_err(), "a read-only directory refuses the write");
    assert_eq!(entries, vec!["prefs.json"], "no temporary file is left");
    assert_eq!(fs::read_to_string(&path).expect("read"), fixture());
    assert_eq!(
        store.current().preferences().checks.mac_minutes,
        MacMinutes::Fifteen,
        "the old settings stay published"
    );
    assert_eq!(problem_of(&store), None);
    fs::remove_dir_all(root).expect("clean up");
}

#[test]
fn apply_follows_a_symlink_and_preserves_the_target_permissions() {
    let root = scratch("symlink");
    let checkout = root.join("dotfiles");
    let real = checkout.join("real");
    fs::create_dir_all(&real).expect("real dir");
    let target = real.join("prefs.json");
    fs::write(&target, fixture()).expect("preferences");
    fs::set_permissions(&target, fs::Permissions::from_mode(0o640)).expect("target mode");
    let link = checkout.join("prefs.json");
    symlink(Path::new("real/prefs.json"), &link).expect("symlink");
    let store = SettingsStore::new(&checkout, declared_at("prefs.json")).expect("store");
    assert_eq!(problem_of(&store), None);

    let changed = changed_preferences();
    let expected = Preferences::parse(&changed)
        .expect("changed")
        .to_json()
        .expect("json");
    apply(&store, &changed).expect("apply through symlink");

    assert!(
        fs::symlink_metadata(&link)
            .expect("link metadata")
            .file_type()
            .is_symlink(),
        "the symlink is still a symlink"
    );
    assert_eq!(
        fs::read_link(&link).expect("read link"),
        Path::new("real/prefs.json")
    );
    assert_eq!(fs::read_to_string(&target).expect("target read"), expected);
    let mode = fs::metadata(&target)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o640, "the target permissions are kept");
    let entries: Vec<String> = fs::read_dir(&real)
        .expect("read dir")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(entries, vec!["prefs.json"], "no temporary file is left");
    fs::remove_dir_all(root).expect("clean up");
}

/// An editor that saves while macbar does must have the last word.
#[test]
fn an_edit_saved_during_macbars_own_is_never_lost() {
    let (root, checkout, store) =
        checkout_with_preferences("last-word", "modules/home/macbar.json");
    let path = checkout.join("modules/home/macbar.json");
    let toggled = fixture().replace("\"template\"", "\"colour\"");
    let outside = [
        fixture().replace("\"Warp\"", "\"Terminal\""),
        fixture().replace("\"VS Code\"", "\"Zed\""),
    ];
    let last = fixture().replace("\"map\"", "\"menu\"");
    for _ in 0..200 {
        fs::write(&path, fixture()).expect("start over");
        store.reread();
        thread::scope(|scope| {
            scope.spawn(|| {
                for text in outside.iter().chain([&last]) {
                    let new = root.join("outside.json");
                    fs::write(&new, text).expect("write beside it");
                    fs::rename(&new, &path).expect("an atomic save");
                }
            });
            apply(&store, &toggled).ok();
        });
        let file = fs::read_to_string(&path).expect("the preferences file");
        assert_eq!(file, last);
    }
    fs::remove_dir_all(root).expect("clean up");
}
