//! The Settings window from both sides: a press on its real controls reaches
//! Rust as an edit of what the window showed, and a control moves only when
//! Rust answers. Runs without the standard harness, on the main thread.

mod native;

use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use macbar::settings::{Edit, Preferences};
use macbar::settings_window::{self, Content, Handlers};
use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearanceNameAqua, NSButton, NSControl, NSControlStateValueOn, NSPopUpButton, NSSwitch,
    NSView, NSWindow,
};

static EDITS: Mutex<Vec<Edit>> = Mutex::new(Vec::new());
static OPENED: AtomicUsize = AtomicUsize::new(0);
static CLOSED: AtomicUsize = AtomicUsize::new(0);

const SETTLE: Duration = Duration::from_millis(600);

fn main() {
    // SAFETY: AppKit's own constant, loaded with the framework.
    let app = native::start(unsafe { NSAppearanceNameAqua });
    settings_window::install(Handlers {
        change: Box::new(|json| {
            let edit = Edit::parse(json).expect("an edit");
            EDITS.lock().expect("edits").push(edit);
        }),
        open_file: Box::new(|| {
            OPENED.fetch_add(1, Ordering::SeqCst);
        }),
        closed: Box::new(|| {
            CLOSED.fetch_add(1, Ordering::SeqCst);
        }),
    });
    let content = native::content();
    settings_window::show(content.clone());
    native::wait(SETTLE);
    let window = native::window(&app);
    assert_eq!(window.title().to_string(), "General");
    click(&open_file_button(&window));
    assert_eq!(OPENED.load(Ordering::SeqCst), 1, "the file was asked for");

    native::select_pane(&window, 1);
    assert_eq!(window.title().to_string(), "Notifications");
    assert_eq!(states(&window), [true, false, false, true, false]);
    click(&switches(&window)[1]);
    let mut warns = content.preferences.clone();
    warns.notify.doctor_warns = true;
    let edit = Edit {
        from: content.preferences.clone(),
        to: warns.clone(),
    };
    assert_eq!(*EDITS.lock().expect("edits"), [edit]);
    answer(&content, &warns);
    assert_eq!(
        states(&window),
        [true, true, false, true, false],
        "an accepted edit shows"
    );

    let controls_before = switches(&window);
    click(&controls_before[2]);
    settings_window::update(Content {
        preferences: warns.clone(),
        error: Some("not saved".to_owned()),
        ..content.clone()
    });
    native::wait(SETTLE);
    assert_eq!(
        states(&window),
        [true, true, false, true, false],
        "a refused edit goes back"
    );
    assert_eq!(
        switches(&window),
        controls_before,
        "the error leaves the controls, and so the focus, in place"
    );

    let height = window.frame().size.height;
    let mut quiet = warns.clone();
    quiet.notify.quiet_hours.enabled = true;
    answer(&content, &warns);
    let plain = window.frame().size.height;
    assert!(plain < height, "the window shrinks when the error goes");
    answer(&content, &quiet);
    assert!(
        window.frame().size.height > plain,
        "the window grows for the two times"
    );

    settings_window::update(Content {
        problem: Some("macbar.json is not JSON".to_owned()),
        ..content
    });
    native::wait(SETTLE);
    assert!(
        switches(&window).iter().all(|switch| !switch.isEnabled()),
        "nothing can be edited while the file cannot be read"
    );

    macbar::native::close_windows();
    native::wait(SETTLE);
    assert!(!window.isVisible());
    assert_eq!(CLOSED.load(Ordering::SeqCst), 1);
    println!("native windows: ok");
}

/// Rust accepts an edit.
fn answer(content: &Content, preferences: &Preferences) {
    settings_window::update(Content {
        preferences: preferences.clone(),
        ..content.clone()
    });
    native::wait(SETTLE);
}

fn states(window: &NSWindow) -> Vec<bool> {
    switches(window)
        .iter()
        .map(|switch| switch.state() == NSControlStateValueOn)
        .collect()
}

fn click(control: &NSControl) {
    // SAFETY: performClick is an action on the main thread, with no sender.
    unsafe { control.performClick(None) };
    native::wait(Duration::from_millis(100));
}

/// The General pane's one push button. Where AppKit backs a picker, it is a
/// button too, so those are left out.
fn open_file_button(window: &NSWindow) -> Retained<NSButton> {
    let mut buttons: Vec<Retained<NSButton>> = controls(window);
    buttons.retain(|button| button.downcast_ref::<NSPopUpButton>().is_none());
    let [button] = buttons.as_slice() else {
        let classes: Vec<_> = buttons.iter().map(|button| button.class()).collect();
        panic!("not one push button in General: {classes:?}");
    };
    button.clone()
}

/// The pane's switches from top to bottom. SwiftUI backs each with AppKit's.
fn switches(window: &NSWindow) -> Vec<Retained<NSSwitch>> {
    controls(window)
}

fn controls<Control: Message + objc2::DowncastTarget>(window: &NSWindow) -> Vec<Retained<Control>> {
    fn collect<Control: Message + objc2::DowncastTarget>(
        view: &NSView,
        found: &mut Vec<Retained<Control>>,
    ) {
        if let Some(control) = view.downcast_ref::<Control>() {
            found.push(control.retain());
        }
        for child in view.subviews().iter() {
            collect(&child, found);
        }
    }
    let mut found = Vec::new();
    collect(&window.contentView().expect("content"), &mut found);
    found
}
