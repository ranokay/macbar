//! The glue between the settings store and the native Settings window: the
//! content it shows, and the handlers it reports edits and failures through.

use std::path::Path;
use std::sync::Arc;

use crate::about;
use crate::dock::Dock;
use crate::launch;
use crate::settings::Preferences;
use crate::settings_window::{self, App, Content, Handlers};
use crate::store::SettingsStore;

/// Everything the Settings window shows for the store's current state.
pub fn content(store: &SettingsStore, error: Option<String>, home: Option<&Path>) -> Content {
    let (settings, problem) = store.state();
    let declared = settings.declared();
    let preferences: &Preferences = settings.preferences();
    Content {
        preferences: preferences.to_value(),
        terminals: declared
            .terminals
            .iter()
            .map(|(name, terminal)| App {
                name: name.clone(),
                bundle_id: terminal.bundle_id.as_str().to_owned(),
            })
            .collect(),
        editors: declared
            .editors
            .iter()
            .map(|(name, editor)| App {
                name: name.clone(),
                bundle_id: editor.bundle_id.as_str().to_owned(),
            })
            .collect(),
        file: about::abbreviate_home(&store.preferences_path(), home),
        problem,
        error,
    }
}

/// Sets the Settings window's handlers: edits go to the store, opening the
/// file uses the chosen editor, and closing releases the Dock icon.
pub fn install(store: &SettingsStore, dock: &Dock, changed: Arc<dyn Fn() + Send + Sync>) {
    let change_store = store.clone();
    let change_callback = Arc::clone(&changed);
    let open_store = store.clone();
    let closed_dock = dock.clone();
    settings_window::install(Handlers {
        change: Box::new(move |text| {
            let error = change_store.apply(text).err();
            let home = home_dir();
            let content = content(&change_store, error, home.as_deref());
            settings_window::update(content);
            change_callback();
        }),
        open_file: Box::new(move || {
            let settings = open_store.current();
            let editor = settings.editor();
            let name = settings.editor_name().to_owned();
            let path = open_store.preferences_path();
            let error = if !path.exists() {
                Some(format!("{} does not exist", path.display()))
            } else {
                let argv = editor.argv(&path, None);
                launch::open_in_editor(editor, &name, &argv.args, None)
                    .err()
                    .map(|err| format!("{name} did not start: {err}"))
            };
            let home = home_dir();
            let content = content(&open_store, error, home.as_deref());
            settings_window::update(content);
        }),
        closed: Box::new(move || closed_dock.settings_closed()),
    });
}

fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME").map(std::path::PathBuf::from)
}
