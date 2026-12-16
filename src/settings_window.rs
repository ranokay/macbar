//! The Settings window. SwiftUI draws it (`swift/`), because a settings form
//! made of the system's own controls is what Rune cannot give (WA-009); this
//! module is the only Rust that knows about it.
//!
//! The window owns no state. It shows the [`Content`] it was last given and
//! reports each edit as a whole preferences document; whoever handles the edit
//! answers with [`update`], which either carries the accepted value or puts
//! the old one back with the reason.

use serde::Serialize;

/// Everything the window shows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Content {
    /// The preferences document, as `docs/settings.md` defines it.
    pub preferences: serde_json::Value,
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

/// What the window reports, always on the main thread.
pub struct Handlers {
    /// An edit: the whole preferences document as JSON.
    pub change: Box<dyn Fn(&str) + Send + Sync>,
    /// Open the preferences file in the chosen editor.
    pub open_file: Box<dyn Fn() + Send + Sync>,
    /// The window closed.
    pub closed: Box<dyn Fn() + Send + Sync>,
}

/// Sets who hears from the window. Call once, before [`show`].
pub fn install(_handlers: Handlers) {}

/// Opens the window, or brings it to the front, showing `content`. From any
/// thread, like the functions below.
pub fn show(_content: Content) {}

/// Shows `content` in the window if it is open.
pub fn update(_content: Content) {}

/// Closes the window if it is open.
pub fn close() {}
