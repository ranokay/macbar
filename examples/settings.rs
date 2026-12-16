//! The Settings window over the fixtures in `tests/settings/`, for headless
//! renders: `cargo run --example settings -- --snap OUT.png --scene general
//! --theme dark --settle`. The verify-macbar skill's `settings` command renders
//! every scene.

#[path = "../tests/settings_window/fixture.rs"]
mod fixture;

use std::fs;
use std::path::Path;
use std::sync::Arc;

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
        write(window, "\"map\"", "\"maps\"");
        let home = window.home.take().expect("a home directory");
        *window = over(&home);
    }),
    ("error", |window| {
        write(window, "\"Warp\"", "\"Terminal\"");
        window.edit(|preferences| preferences.icon = IconStyle::Colour);
    }),
];

/// Changes the preferences file behind the window's back.
fn write(window: &SettingsWindow, old: &str, new: &str) {
    let home = window.home.as_deref().expect("a home directory");
    let preferences = fixture::PREFERENCES.replace(old, new);
    fs::write(fixture::file(home), preferences).expect("write the preferences");
}

/// The window over the preferences file in `home`.
fn over(home: &Path) -> SettingsWindow {
    let mut window = SettingsWindow::new(fixture::open(home), |_, _, _, _| Ok(()));
    window.home = Some(home.to_owned());
    window.load_icons(Arc::new(|| {}), true);
    window
}

fn main() {
    let home = tempfile::tempdir().expect("a home directory");
    fixture::store(home.path(), fixture::PREFERENCES);
    let path = home.path().to_owned();
    settings_window::app(SCENES).init(move || over(&path)).run();
}
