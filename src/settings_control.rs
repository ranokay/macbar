//! Joins the settings store and the native Settings window: what the window
//! shows, and what its edits do.

use std::path::Path;

use crate::about;
use crate::dock::Dock;
use crate::launch;
use crate::native;
use crate::settings_window::{self, App, Content, Handlers};
use crate::store::SettingsStore;

/// Everything the window shows for the store's current state.
pub fn content(store: &SettingsStore, error: Option<String>, home: Option<&Path>) -> Content {
    let (settings, problem) = store.state();
    let declared = settings.declared();
    let file = about::abbreviate_home(store.path(), home);
    Content {
        preferences: settings.preferences().clone(),
        terminals: declared
            .terminals
            .iter()
            .map(|(name, terminal)| App::new(name, terminal.bundle_id.as_str()))
            .collect(),
        editors: declared
            .editors
            .iter()
            .map(|(name, editor)| App::new(name, editor.bundle_id.as_str()))
            .collect(),
        problem: problem.map(|problem| format!("{file}: {problem}")),
        file,
        error,
    }
}

/// Opens the window, or brings it to the front, with what the store holds.
pub fn show(store: &SettingsStore) {
    let store = store.clone();
    native::on_main(move || settings_window::show(current(&store, None)));
}

/// Brings an open window up to date. The store is read on the main thread,
/// where edits arrive, so an update queued earlier never undoes a later one.
pub fn update(store: &SettingsStore, error: Option<String>) {
    let store = store.clone();
    native::on_main(move || settings_window::update(current(&store, error)));
}

/// Connects the window: an edit goes to the store and then to `changed`, the
/// file opens in the chosen editor, and closing releases the Dock icon.
pub fn install(store: &SettingsStore, dock: &Dock, changed: impl Fn() + Send + Sync + 'static) {
    let edited = store.clone();
    let opened = store.clone();
    let dock = dock.clone();
    settings_window::install(Handlers {
        change: Box::new(move |edit| {
            update(&edited, edited.apply(edit).err());
            changed();
        }),
        open_file: Box::new(move || open_file(&opened)),
        closed: Box::new(move || dock.settings_closed()),
    });
}

fn open_file(store: &SettingsStore) {
    let settings = store.current();
    let late = store.clone();
    let started = launch::open_in_editor(
        settings.editor_name(),
        settings.editor(),
        &settings.editor().args(store.path(), None),
        Box::new(move |error| update(&late, Some(error))),
    );
    update(store, started.err());
}

fn current(store: &SettingsStore, error: Option<String>) -> Content {
    content(store, error, std::env::home_dir().as_deref())
}
