//! The Settings window. SwiftUI draws it (`swift/`), because a settings form
//! made of the system's own controls is what Rune cannot give (WA-009); this
//! module is the only Rust that knows about it.
//!
//! The window owns no state. It shows the [`Content`] it was last given and
//! reports each edit as the preferences it showed and what they should become;
//! whoever handles the edit answers with [`update`], which either carries the
//! accepted value or puts the old one back with the reason.

use std::ffi::{CStr, c_char};
use std::sync::OnceLock;

use rune_notify::Permission;
use serde::Serialize;

use crate::native;
use crate::settings::Preferences;

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content {
    pub preferences: Preferences,
    pub terminals: Vec<App>,
    pub editors: Vec<App>,
    /// The preferences file, with the home directory as `~`.
    pub file: String,
    /// Why the file cannot be used. The form is disabled while it is set, so
    /// an edit never replaces a file macbar could not read.
    pub problem: Option<String>,
    /// Why the last edit was refused or not saved.
    pub error: Option<String>,
}

/// An app one of the pickers offers; its icon comes from the bundle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct App {
    pub name: String,
    pub bundle_id: String,
}

impl App {
    pub fn new(name: impl Into<String>, bundle_id: impl Into<String>) -> App {
        App {
            name: name.into(),
            bundle_id: bundle_id.into(),
        }
    }
}

/// What the window reports, always on the main thread.
pub struct Handlers {
    /// An edit, as the JSON of [`crate::settings::Edit`].
    pub change: Box<dyn Fn(&str) + Send + Sync>,
    /// Open the preferences file in the chosen editor.
    pub open_file: Box<dyn Fn() + Send + Sync>,
    /// The window closed.
    pub closed: Box<dyn Fn() + Send + Sync>,
}

static HANDLERS: OnceLock<Handlers> = OnceLock::new();

/// Sets who hears from the window. Call once, before [`show`].
pub fn install(handlers: Handlers) {
    if HANDLERS.set(handlers).is_err() {
        eprintln!("macbar: the Settings window's handlers were already installed");
        return;
    }
    native::on_main(|| {
        // SAFETY: on the main thread, with functions that live as long as the
        // program.
        unsafe {
            macbar_settings_install(change, open_file, open_notification_settings, closed);
        }
    });
    rune_notify::on_permission_change(show_permission);
}

/// Opens the window, or brings it to the front, showing `content`. From any
/// thread, like the functions below.
pub fn show(content: Content) {
    native::send(&content, macbar_settings_show);
    rune_notify::permission(show_permission);
}

/// Shows `content` in the window if it is open.
pub fn update(content: Content) {
    native::send(&content, macbar_settings_update);
}

fn show_permission(permission: Permission) {
    let off = permission == Permission::Denied;
    native::on_main(move || {
        // SAFETY: on the main thread.
        unsafe { macbar_settings_notifications(off) }
    });
}

extern "C" fn change(json: *const c_char) {
    // SAFETY: Swift passes a string that stays valid for this call.
    let json = unsafe { CStr::from_ptr(json) };
    if let (Some(handlers), Ok(json)) = (HANDLERS.get(), json.to_str()) {
        (handlers.change)(json);
    }
}

extern "C" fn open_file() {
    if let Some(handlers) = HANDLERS.get() {
        (handlers.open_file)();
    }
}

extern "C" fn open_notification_settings() {
    if let Err(err) = rune_notify::open_settings() {
        eprintln!("macbar: the notification settings did not open: {err}");
    }
}

extern "C" fn closed() {
    if let Some(handlers) = HANDLERS.get() {
        (handlers.closed)();
    }
}

// swift/Bridge.swift
unsafe extern "C" {
    fn macbar_settings_install(
        change: extern "C" fn(*const c_char),
        open_file: extern "C" fn(),
        open_notification_settings: extern "C" fn(),
        closed: extern "C" fn(),
    );
    fn macbar_settings_show(json: *const c_char);
    fn macbar_settings_update(json: *const c_char);
    fn macbar_settings_notifications(off: bool);
}
