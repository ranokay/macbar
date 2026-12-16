//! The Settings window over the fixtures in `tests/settings/`, for headless
//! renders: `cargo run --example settings -- --snap OUT.png --scene general
//! --theme dark --settle`. The verify-macbar skill's `settings` command renders
//! every scene.

#[path = "../tests/settings_window/fixture.rs"]
mod fixture;

use std::path::PathBuf;
use std::sync::Arc;
use std::{env, fs};

use macbar::settings::IconStyle;
use macbar::settings_window::{self, Pane, Scenes, SettingsWindow};

const SCENES: Scenes = &[
    ("general", |_| {}),
    ("notifications", |window| {
        window.edit(|preferences| preferences.notify.quiet_hours.enabled = true);
        window.pane = Pane::Notifications;
    }),
    ("notifications-off", |window| {
        window.pane = Pane::Notifications;
        window.notifications_off = true;
    }),
    ("problem", |window| {
        *window = over(&fixture::PREFERENCES.replace("\"map\"", "\"maps\""));
    }),
    ("error", |window| {
        let preferences = fixture::PREFERENCES.replace("\"Warp\"", "\"Terminal\"");
        fs::write(fixture::file(&home()), preferences).expect("write the preferences");
        window.edit(|preferences| preferences.icon = IconStyle::Colour);
    }),
];

/// Holds the preferences the window shows and edits.
fn home() -> PathBuf {
    env::temp_dir().join("macbar-settings")
}

fn over(preferences: &str) -> SettingsWindow {
    let store = fixture::store(&home(), preferences);
    let mut window = SettingsWindow::new(store, |_, _, _, _| Ok(()));
    window.load_icons(Arc::new(|| {}), true);
    window
}

fn main() {
    // SAFETY: nothing else runs yet. The window shows paths below `HOME` as `~`.
    unsafe { env::set_var("HOME", home()) };
    settings_window::app(SCENES)
        .init(|| over(fixture::PREFERENCES))
        .run();
}
