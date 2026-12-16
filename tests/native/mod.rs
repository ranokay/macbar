//! Runs the native windows inside a test or an example: they are real AppKit
//! windows, but the process may not come to the front, so nothing appears on
//! the desktop.

use std::time::Duration;

use macbar::settings::Preferences;
use macbar::settings_window::{App, Content};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceName, NSApplication, NSApplicationActivationPolicy,
    NSTabViewController, NSWindow,
};
use objc2_foundation::{NSDate, NSRunLoop};

pub fn content() -> Content {
    Content {
        preferences: Preferences::parse(include_str!("../settings/preferences.json"))
            .expect("preferences fixture"),
        terminals: vec![
            App::new("Terminal", "com.apple.Terminal"),
            App::new("Warp", "dev.warp.Warp-Stable"),
        ],
        editors: vec![
            App::new("VS Code", "com.microsoft.VSCode"),
            App::new("Zed", "dev.zed.Zed"),
        ],
        file: "~/dotfiles/modules/home/macbar.json".to_owned(),
        problem: None,
        error: None,
    }
}

pub fn start(appearance: &NSAppearanceName) -> Retained<NSApplication> {
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    app.setAppearance(NSAppearance::appearanceNamed(appearance).as_deref());
    app.finishLaunching();
    app
}

pub fn wait(time: Duration) {
    NSRunLoop::currentRunLoop()
        .runUntilDate(&NSDate::dateWithTimeIntervalSinceNow(time.as_secs_f64()));
}

/// The app's one visible window.
pub fn window(app: &NSApplication) -> Retained<NSWindow> {
    app.windows()
        .iter()
        .find(|window| window.isVisible())
        .expect("a visible window")
}

pub fn select_pane(window: &NSWindow, index: isize) {
    window
        .contentViewController()
        .and_then(|controller| controller.downcast::<NSTabViewController>().ok())
        .expect("the panes")
        .setSelectedTabViewItemIndex(index);
    wait(Duration::from_millis(600));
}
