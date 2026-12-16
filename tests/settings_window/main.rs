//! The Settings window over a real preferences file: what its controls save,
//! and what it shows when the file says otherwise.

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use macbar::settings::{ClickOpens, IconStyle, Preferences};
use macbar::settings_window::{self, Pane, SettingsWindow};
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use tempfile::TempDir;

mod fixture;

/// The window over a checkout of its own, as the app runs it.
struct Harness {
    rt: Runtime<SettingsWindow>,
    home: TempDir,
    changes: Arc<AtomicUsize>,
    now: f64,
}

impl Harness {
    fn new() -> Harness {
        Harness::over(fixture::PREFERENCES)
    }

    fn over(preferences: &str) -> Harness {
        let home = tempfile::tempdir().expect("a home directory");
        let store = fixture::store(home.path(), preferences);
        let mut window = SettingsWindow::new(store, |_, _, _, _| Ok(()));
        let changes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&changes);
        window.changed = Some(Box::new(move || {
            counter.fetch_add(1, Ordering::Relaxed);
        }));
        let mut rt = Runtime::new(
            window,
            settings_window::view,
            (settings_window::WIDTH, 600.0),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        Harness {
            rt,
            home,
            changes,
            now: 0.0,
        }
    }

    /// Draws past every animation a change starts.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.now += 0.5;
            self.rt.frame(self.now);
        }
    }

    fn click(&mut self, key: &str) {
        assert!(self.rt.find(key).is_some(), "nothing is keyed {key}");
        self.rt.click(key);
        self.settle();
    }

    /// Opens the pop-up button `key`, checks what its menu ticks, and picks.
    fn pick(&mut self, key: &str, ticked: &str, title: &str) {
        self.click(&format!("{key}-trigger"));
        let menu = self.rt.popup_menu().expect("a menu");
        let item = menu.find(ticked).expect("the current value");
        assert!(item.is_checked(), "{ticked} is ticked");
        assert!(menu.find(title).is_some(), "the menu offers {title}");
        self.rt.resolve_popup(Some(title)).expect("a pick");
        self.settle();
    }

    fn pane(&mut self, pane: Pane) {
        self.click(&format!("pane:{}", pane.title()));
        assert_eq!(self.rt.state.pane, pane);
    }

    fn file(&self) -> PathBuf {
        fixture::file(self.home.path())
    }

    fn saved(&self) -> Preferences {
        let text = fs::read_to_string(self.file()).expect("the preferences file");
        Preferences::parse(&text).expect("valid preferences")
    }

    fn shows(&self, text: &str) -> bool {
        self.rt.accessibility_json().to_string().contains(text)
    }
}

#[test]
fn a_picker_offers_the_choices_in_a_native_menu_and_saves_the_pick() {
    let mut window = Harness::new();
    window.pick("icon", "Monochrome", "Coloured by state");
    assert_eq!(window.saved().icon, IconStyle::Colour);
    window.pick("github", "Every 30 minutes", "Every hour");
    assert_eq!(u64::from(window.saved().checks.github_minutes), 60);
    window.pick("terminal", "Warp", "Terminal");
    assert_eq!(window.saved().terminal, "Terminal");
    assert!(window.shows("Coloured by state"));
    assert_eq!(window.changes.load(Ordering::Relaxed), 3);

    window.click("editor-trigger");
    window.rt.resolve_popup(None).expect("closing the menu");
    window.settle();
    assert_eq!(window.changes.load(Ordering::Relaxed), 3);
}

#[test]
fn a_switch_saves_at_once() {
    let mut window = Harness::new();
    window.pane(Pane::Notifications);
    assert_eq!(window.rt.window_title(), Some("Notifications"));
    let before = window.saved();
    window.click("doctor-warns");
    let mut expected = before;
    expected.notify.doctor_warns = true;
    assert_eq!(window.saved(), expected);
    window.click("doctor-warns");
    expected.notify.doctor_warns = false;
    window.pick("click-opens", "The Map", "The menu");
    expected.notify.click_opens = ClickOpens::Menu;
    assert_eq!(window.saved(), expected);
}

#[test]
fn quiet_hours_ask_for_their_times_only_while_they_are_on() {
    let mut window = Harness::new();
    window.pane(Pane::Notifications);
    assert!(window.rt.find("quiet-from").is_none());
    window.click("quiet-hours");
    assert!(window.saved().notify.quiet_hours.enabled);

    window.click("quiet-from-hour");
    for digit in ['2', '1'] {
        window.rt.key(KeyEvent {
            key: Key::Text(digit.to_string()),
            mods: Mods::default(),
        });
    }
    window.click("quiet-hours");
    let quiet = window.saved().notify.quiet_hours;
    assert_eq!(quiet.from.to_string(), "21:00");
    assert_eq!(quiet.to.to_string(), "08:00");
    assert!(!quiet.enabled);
    assert!(window.rt.find("quiet-from").is_none());
}

#[test]
fn a_file_macbar_cannot_read_disables_the_controls_until_it_is_fixed() {
    let broken = fixture::PREFERENCES.replace("\"map\"", "\"maps\"");
    let mut window = Harness::over(&broken);
    assert!(window.shows("expected `map` or `menu`"));
    window.click("icon-trigger");
    assert!(window.rt.popup_menu().is_none());
    window.pane(Pane::Notifications);
    window.click("doctor-warns");
    assert_eq!(window.changes.load(Ordering::Relaxed), 0);
    assert_eq!(fs::read_to_string(window.file()).expect("read"), broken);
}

#[test]
fn a_refused_edit_says_why_and_shows_what_the_file_holds() {
    let mut window = Harness::new();
    let external = fixture::PREFERENCES.replace("\"Warp\"", "\"Terminal\"");
    fs::write(window.file(), &external).expect("an edit from outside");
    window.pick("icon", "Monochrome", "Coloured by state");
    assert!(window.shows("Not saved: the file had changed. Try again."));
    assert_eq!(window.saved().icon, IconStyle::Template);
    assert_eq!(window.saved().terminal, "Terminal");

    window.pick("icon", "Monochrome", "Coloured by state");
    assert!(!window.shows("Not saved"));
    assert_eq!(window.saved().icon, IconStyle::Colour);
}

#[test]
fn notifications_macos_hides_are_a_notice_on_their_pane() {
    let mut window = Harness::new();
    window
        .rt
        .update(|window, _| window.notifications_off = true);
    window.settle();
    assert!(window.rt.find("notifications-off").is_none());
    window.pane(Pane::Notifications);
    assert!(window.rt.find("notifications-off").is_some());
}

#[test]
fn a_file_that_does_not_open_is_an_error_in_the_window() {
    let home = tempfile::tempdir().expect("a home directory");
    let store = fixture::store(home.path(), fixture::PREFERENCES);
    let window = SettingsWindow::new(store, |_, _, _, _| Err("No editor.".to_owned()));
    let size = (settings_window::WIDTH, 600.0);
    let mut rt = Runtime::new(window, settings_window::view, size, Env::new(true, 1.0));
    rt.frame(0.0);
    rt.click("open-file");
    rt.frame(1.0);
    assert!(rt.accessibility_json().to_string().contains("No editor."));
}
