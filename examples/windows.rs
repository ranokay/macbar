//! Headless renders of the Settings tabs and About over the fixtures:
//! `cargo run --example windows -- --snap OUT.png --scene about --theme dark
//! --settle`. Each scene has its own page size; `--settings PATH` overrides
//! the default `tests/fixtures/settings.json`.

use std::fs;
use std::path::PathBuf;
use std::process;
use std::sync::OnceLock;

use macbar::report::{DoctorRow, Status};
use macbar::settings::Settings;
use macbar::window::{self, Page, SettingsTab, Window};
use rune::AppSpec;

const SETTINGS: &str = include_str!("../tests/fixtures/settings.json");
const STATUS: &str = include_str!("../tests/fixtures/map/status.json");
const DOCTOR: &str = include_str!("../tests/fixtures/map/doctor.json");

/// The one value of `flag`, given as `flag VALUE` or `flag=VALUE`. A flag
/// with no value, an empty value, or given twice is refused.
fn arg_value(flag: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    let prefix = format!("{flag}=");
    let mut found = None;
    while let Some(arg) = args.next() {
        let value = if arg == flag {
            args.next()
        } else if let Some(value) = arg.strip_prefix(&prefix) {
            Some(value.to_owned())
        } else {
            continue;
        };
        match value {
            Some(value) if !value.is_empty() => {
                if found.replace(value).is_some() {
                    refuse(&format!("{flag} is given twice"));
                }
            }
            _ => refuse(&format!("{flag} needs a value")),
        }
    }
    found
}

fn refuse(message: &str) -> ! {
    eprintln!("windows: {message}");
    process::exit(2);
}

/// The settings every scene shows: `--settings PATH`, or the fixture. Read
/// once, and a file that can't be read or parsed is refused like a bad flag.
fn settings() -> Settings {
    static SETTINGS_READ: OnceLock<Settings> = OnceLock::new();
    SETTINGS_READ
        .get_or_init(|| {
            let Some(path) = arg_value("--settings") else {
                return Settings::parse(SETTINGS).expect("settings fixture");
            };
            let text = fs::read_to_string(&path)
                .unwrap_or_else(|err| refuse(&format!("cannot read {path}: {err}")));
            Settings::parse(&text).unwrap_or_else(|err| refuse(&format!("{path}: {err}")))
        })
        .clone()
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

/// The page size of the state a scene renders, taken from the scene itself so
/// a snapshot matches the real window. An unknown scene is refused.
fn scene_size(scene: Option<&str>) -> (f32, f32) {
    let mut state = init();
    if let Some(name) = scene {
        let Some((_, apply)) = SCENES.iter().find(|(known, _)| *known == name) else {
            let known: Vec<&str> = SCENES.iter().map(|(known, _)| *known).collect();
            refuse(&format!(
                "unknown scene {name}; known: {}",
                known.join(", ")
            ));
        };
        apply(&mut state);
    }
    state.page.size(state.settings_tab)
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
