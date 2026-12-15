//! Headless renders of the Settings tabs and About over the fixtures:
//! `cargo run --example windows -- --snap OUT.png --scene about --theme dark
//! --settle`. Each scene has its own page size; `--settings PATH` overrides
//! the default `tests/fixtures/settings.json`.

use std::fs;
use std::path::PathBuf;

use macbar::report::{DoctorRow, Status};
use macbar::settings::Settings;
use macbar::window::{self, Page, SettingsTab, Window};
use rune::AppSpec;

const SETTINGS: &str = include_str!("../tests/fixtures/settings.json");
const STATUS: &str = include_str!("../tests/fixtures/map/status.json");
const DOCTOR: &str = include_str!("../tests/fixtures/map/doctor.json");

fn arg_value(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    let prefix = format!("{flag}=");
    while let Some(arg) = args.next() {
        if arg == flag {
            return args.next();
        }
        if let Some(value) = arg.strip_prefix(&prefix) {
            return Some(value.to_owned());
        }
    }
    None
}

fn settings() -> Settings {
    match arg_value("--settings") {
        Some(path) => {
            let text =
                fs::read_to_string(&path).unwrap_or_else(|err| panic!("cannot read {path}: {err}"));
            Settings::parse(&text).unwrap_or_else(|err| panic!("{path}: {err}"))
        }
        None => Settings::parse(SETTINGS).expect("settings fixture"),
    }
}

fn init() -> Window {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        settings(),
        |_, _, _| Ok(()),
    );
    state.log = Some(PathBuf::from("/Users/me/Library/Logs/macbar.log"));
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

fn scene_size(scene: Option<&str>) -> (f32, f32) {
    match scene {
        Some("settings-notifications") => Page::Settings.size(SettingsTab::Notifications),
        Some("settings-actions") => Page::Settings.size(SettingsTab::Actions),
        Some("about") => Page::About.size(SettingsTab::General),
        _ => Page::Settings.size(SettingsTab::General),
    }
}

fn main() {
    let scene = arg_value("--scene");
    let size = scene_size(scene.as_deref());
    rune::App::new(AppSpec {
        scenes: SCENES,
        min_size: Some(size),
        on_key: Some(window::on_key),
        ..AppSpec::new("Macbar", size, init, window::view)
    })
    .chrome(rune::Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 25.0)),
        drag_regions: true,
    })
    .run();
}
