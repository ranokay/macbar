//! The Rune window: the Map with its sidebar, grouped list and detail pane.
//! The Settings and About windows are native (`settings_window`, `about_panel`).

use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use rune::{AppHandle, Cx, El, KeyEvent, QuitReason, QuitResponse, TextEdit, Tx};
use rune_kit::shell::{self, PaneState};

use crate::dock::Dock;
use crate::inventory::Inventory;
use crate::launch::Failed;
use crate::mac::Reading;
use crate::map::{Item, Section};
use crate::menu::{Action, OnAction};
use crate::native;
use crate::place;
use crate::report::{DoctorRow, Status};
use crate::settings::Editor;
use crate::store::SettingsStore;

mod detail;
mod map;

/// [`crate::launch::open_in_editor`], or a stand-in for it in tests and renders.
pub type OpenFile = fn(&str, &Editor, &[OsString], Failed) -> Result<(), String>;

pub const SIZE: (f32, f32) = (1100.0, 700.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 460.0);

pub struct Window {
    pub checkout: PathBuf,
    pub store: SettingsStore,
    /// `None` until the first `mac inventory --json` answers.
    pub inventory: Option<Reading<Inventory>>,
    pub status: Option<Reading<Status>>,
    pub doctor: Option<Reading<Vec<DoctorRow>>>,
    pub items: Vec<Item>,
    pub section: Section,
    pub query: TextEdit,
    pub selected: Option<String>,
    pub sidebar: PaneState,
    pub inspector: PaneState,
    /// The editor arguments last run for the selected Map item, each click's
    /// its own.
    pub last_opened: Option<Arc<[OsString]>>,
    /// Why that editor run failed, shown under the Map's open button.
    pub open_error: Option<String>,
    pub open_file: OpenFile,
    /// The running app, to report an editor failure that happens after start.
    pub app: Option<AppHandle<Window>>,
    /// The Dock icon owner, told when the Map closes.
    pub dock: Option<Dock>,
    /// Runs what the app menu's About and Settings… ask for.
    pub on_action: Option<OnAction>,
}

impl Window {
    pub fn new(checkout: PathBuf, store: SettingsStore, open_file: OpenFile) -> Window {
        let mut window = Window {
            checkout,
            store,
            inventory: None,
            status: None,
            doctor: None,
            items: Vec::new(),
            section: Section::Status,
            query: TextEdit::new(""),
            selected: None,
            sidebar: PaneState::new(220.0).range(180.0, 320.0),
            inspector: PaneState::new(340.0).range(260.0, 520.0),
            last_opened: None,
            open_error: None,
            open_file,
            app: None,
            dock: None,
            on_action: None,
        };
        window.rebuild();
        window
    }

    pub fn set_inventory(&mut self, inventory: Reading<Inventory>) {
        self.inventory = Some(inventory);
        self.rebuild();
    }

    /// Takes the refresh thread's latest readings; false when nothing changed.
    pub fn set_signals(
        &mut self,
        status: Option<Reading<Status>>,
        doctor: Option<Reading<Vec<DoctorRow>>>,
    ) -> bool {
        if self.status == status && self.doctor == doctor {
            return false;
        }
        self.status = status;
        self.doctor = doctor;
        self.rebuild();
        true
    }

    /// Whether the Map has shown something: the first time it opens it reads
    /// the inventory and the settings itself.
    pub fn has_shown(&self) -> bool {
        self.inventory.is_some()
    }

    fn rebuild(&mut self) {
        let inventory = match &self.inventory {
            Some(Ok(inventory)) => Some(inventory),
            _ => None,
        };
        self.items = crate::map::items(inventory, self.status.as_ref(), self.doctor.as_ref());
        let gone = self
            .selected
            .as_ref()
            .is_some_and(|key| !self.items.iter().any(|item| &item.key == key));
        if gone {
            self.select(None);
        }
    }

    /// Selects an item, or none. What was opened, and why it failed, belong
    /// to the item it was opened for, so they go with the selection.
    pub fn select(&mut self, key: Option<String>) {
        if self.selected != key {
            self.clear_open_state();
        }
        self.selected = key;
    }

    fn clear_open_state(&mut self) {
        self.last_opened = None;
        self.open_error = None;
    }

    /// Shows a section's items, which ends a search.
    pub fn show_section(&mut self, section: Section) {
        self.section = section;
        self.query = TextEdit::new("");
        self.select(None);
    }

    /// Whether a section's data has been read, so its count means something.
    fn read(&self, section: Section) -> bool {
        match section {
            Section::Status => self.status.is_some() || self.doctor.is_some(),
            _ => matches!(self.inventory, Some(Ok(_))),
        }
    }

    pub fn selected_item(&self) -> Option<&Item> {
        let key = self.selected.as_deref()?;
        self.items.iter().find(|item| item.key == key)
    }

    pub fn open_selected(&mut self) {
        let settings = self.store.current();
        let editor = settings.editor();
        let Some(args) = self
            .selected_item()
            .and_then(|item| place::editor_args(&self.checkout, &item.origin, editor))
        else {
            return;
        };
        let args: Arc<[OsString]> = args.into();
        let app = self.app.clone();
        let opened = Arc::clone(&args);
        let failed: Failed = Box::new(move |error| {
            if let Some(app) = app {
                app.update_if(move |window, _| window.open_failed(&opened, error));
            }
        });
        self.open_error = (self.open_file)(settings.editor_name(), editor, &args, failed).err();
        self.last_opened = Some(args);
    }

    /// Records that the editor started with `args` failed later. Only the last
    /// click counts, so `args` has to be that click's own, not just equal;
    /// returns whether the failure was shown.
    pub fn open_failed(&mut self, args: &Arc<[OsString]>, error: String) -> bool {
        let last = self.last_opened.as_ref();
        let shown = last.is_some_and(|last| Arc::ptr_eq(last, args));
        if shown {
            self.open_error = Some(error);
        }
        shown
    }

    pub fn act(&self, action: Action) {
        if let Some(on_action) = &self.on_action {
            on_action(action);
        }
    }

    fn query(&self) -> &str {
        self.query.text.trim()
    }
}

/// Closing the window leaves macbar in the menu bar, without a Dock icon
/// unless the Settings window is open.
pub fn closed(window: &mut Window, _: &mut Tx) {
    if let Some(dock) = &window.dock {
        dock.map_closed();
    }
}

/// ⌘Q and the Dock's Quit close the windows: macbar stays in the menu bar, and
/// its menu's Quit ends it. Logout, restart and shutdown still quit.
pub fn quit_request(_: &mut Window, reason: QuitReason, _: &mut Tx) -> QuitResponse {
    if reason == QuitReason::User {
        native::close_windows();
        QuitResponse::Defer
    } else {
        QuitResponse::Quit
    }
}

pub fn on_key(window: &mut Window, event: &KeyEvent, _: &mut Tx) -> bool {
    if shell::is_sidebar_toggle(event) {
        window.sidebar.toggle();
        return true;
    }
    if event.is_command('f') {
        window.query.focused = true;
        return true;
    }
    false
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    map::view(window, cx)
}
