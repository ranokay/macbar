//! Headless renders of the Settings tabs and About over the fixtures:
//! `cargo run --example windows -- --snap OUT.png --scene settings-general
//! --theme dark --size 560x316 --settle`. Each scene has its own page size:
//! general `560x316`, notifications `560x300`, actions `560x380`, about
//! `360x356`.

use std::path::PathBuf;

use macbar::report::{DoctorRow, Status};
use macbar::settings::Settings;
use macbar::window::{self, Page, SettingsTab, Window};
use rune::AppSpec;

const SETTINGS: &str = include_str!("../tests/fixtures/settings.json");
const STATUS: &str = include_str!("../tests/fixtures/map/status.json");
const DOCTOR: &str = include_str!("../tests/fixtures/map/doctor.json");

fn init() -> Window {
    let settings = Settings::parse(SETTINGS).expect("settings fixture");
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/Users/me"));
    let mut state = Window::new(home.join("dotfiles"), settings, |_, _, _| Ok(()));
    state.log = Some(home.join("Library/Logs/macbar.log"));
    let status: Status = serde_json::from_str(STATUS).expect("status fixture");
    let doctor: Vec<DoctorRow> = serde_json::from_str(DOCTOR).expect("doctor fixture");
    state.set_signals(Some(Ok(status)), Some(Ok(doctor)));
    state
}

fn tab(state: &mut Window, tab: SettingsTab) {
    state.page = Page::Settings;
    state.settings_tab = tab;
}

type Scene = (&'static str, fn(&mut Window));

const SCENES: &[Scene] = &[
    ("settings-general", |state| tab(state, SettingsTab::General)),
    ("settings-notifications", |state| {
        tab(state, SettingsTab::Notifications)
    }),
    ("settings-actions", |state| tab(state, SettingsTab::Actions)),
    ("about", |state| state.page = Page::About),
];

fn main() {
    rune::App::new(AppSpec {
        scenes: SCENES,
        min_size: Some(window::MIN_SIZE),
        on_key: Some(window::on_key),
        ..AppSpec::new(
            "Macbar",
            Page::Settings.size(SettingsTab::General),
            init,
            window::view,
        )
    })
    .chrome(rune::Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 25.0)),
        drag_regions: true,
    })
    .run();
}
