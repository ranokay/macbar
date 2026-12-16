//! The Settings window's store over a home directory of its own, for the test
//! and the renders.

use std::fs;
use std::path::{Path, PathBuf};

use macbar::settings::Declared;
use macbar::store::SettingsStore;

pub const PREFERENCES: &str = include_str!("../settings/preferences.json");

/// The preferences file of the dotfiles checkout in `home`.
pub fn file(home: &Path) -> PathBuf {
    home.join("dotfiles/modules/home/macbar.json")
}

/// The store of a checkout in `home` with these preferences.
pub fn store(home: &Path, preferences: &str) -> SettingsStore {
    let file = file(home);
    fs::create_dir_all(file.parent().expect("a directory")).expect("make the checkout");
    fs::write(&file, preferences).expect("write the preferences");
    open(home)
}

/// The store of the checkout in `home`, as its file is.
pub fn open(home: &Path) -> SettingsStore {
    let declared: Declared =
        serde_json::from_str(include_str!("../settings/declared.json")).expect("declared settings");
    SettingsStore::new(&home.join("dotfiles"), declared).expect("a store")
}
