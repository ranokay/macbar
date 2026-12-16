//! The Map window over the fixture in `tests/fixtures/map/`, for headless
//! renders: `cargo run --example map -- --snap OUT.png --scene apps --theme dark
//! --size 1100x700 --settle`. Scenes select a section and an item, or search.
//! The verify-macbar skill's `map` command renders every scene.

use std::path::PathBuf;

use macbar::inventory::Inventory;
use macbar::map::Section;
use macbar::report::{DoctorRow, Status};
use macbar::store::SettingsStore;
use macbar::window::{self, Window};
use rune::{AppSpec, TextEdit};

const INVENTORY: &str = include_str!("../tests/fixtures/map/inventory.json");
const STATUS: &str = include_str!("../tests/fixtures/map/status.json");
const DOCTOR: &str = include_str!("../tests/fixtures/map/doctor.json");
const DOCTOR_EXTRA: &str = include_str!("../tests/fixtures/map/doctor-extra.json");

fn init() -> Window {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        SettingsStore::defaults(PathBuf::from("/Users/me/dotfiles")),
        |_, _, _, _| Ok(()),
    );
    let status: Status = serde_json::from_str(STATUS).expect("status fixture");
    let doctor: Vec<DoctorRow> = serde_json::from_str(DOCTOR).expect("doctor fixture");
    let inventory: Inventory = serde_json::from_str(INVENTORY).expect("inventory fixture");
    state.set_signals(Some(Ok(status)), Some(Ok(doctor)));
    state.set_inventory(Ok(inventory));
    state
}

/// The fixture's doctor rows plus an `apps` row with undeclared apps and a
/// `login` row, as a newer dotfiles prints them.
fn with_extra_rows(state: &mut Window) {
    let status: Status = serde_json::from_str(STATUS).expect("status fixture");
    let mut doctor: Vec<DoctorRow> = serde_json::from_str(DOCTOR).expect("doctor fixture");
    doctor.extend(serde_json::from_str::<Vec<DoctorRow>>(DOCTOR_EXTRA).expect("extra rows"));
    state.set_signals(Some(Ok(status)), Some(Ok(doctor)));
}

fn show(state: &mut Window, section: Section, item: &str) {
    state.show_section(section);
    state.selected = Some(item.to_owned());
}

type Scene = (&'static str, fn(&mut Window));

const SCENES: &[Scene] = &[
    ("status", |s| show(s, Section::Status, "doctor:defaults")),
    ("apps", |s| show(s, Section::Apps, "app:cask:zed")),
    ("undeclared", |s| {
        with_extra_rows(s);
        show(s, Section::Apps, "undeclared:Found'er");
    }),
    ("settings", |s| {
        show(
            s,
            Section::Settings,
            "setting:system.defaults.dock.tilesize",
        );
    }),
    ("agents", |s| show(s, Section::Agents, "agent:claude-code")),
    ("services", |s| {
        show(s, Section::Services, "service:sh.atuin.daemon")
    }),
    ("login", |s| {
        with_extra_rows(s);
        show(s, Section::Services, "login:Kumo");
    }),
    // A search runs across every section, so no section shows as picked.
    ("search", |s| {
        s.query = TextEdit::new("dock");
        s.selected = Some("setting:system.defaults.dock.autohide".to_owned());
    }),
    // Before `mac` answers: no inventory, status or doctor reading yet.
    ("loading", |s| {
        *s = Window::new(s.checkout.clone(), s.store.clone(), |_, _, _, _| Ok(()));
        s.show_section(Section::Apps);
    }),
];

fn main() {
    rune::App::new(AppSpec {
        scenes: SCENES,
        min_size: Some(window::MIN_SIZE),
        on_key: Some(window::on_key),
        ..AppSpec::new("Macbar", window::SIZE, init, window::view)
    })
    .chrome(rune::Chrome {
        full_size_content: true,
        traffic_lights: Some((16.0, 25.0)),
        drag_regions: true,
    })
    .run();
}
