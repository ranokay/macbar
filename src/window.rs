//! The Rune window ([ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)):
//! the Map with its sidebar, grouped list and detail pane; the read-only
//! Settings window; and About. All three share one light-or-dark theme and
//! only read; the one thing they open is a declaring file in the configured
//! editor, plus the About links.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;

use rune::{AppHandle, Cx, El, KeyEvent, QuitReason, QuitResponse, TextEdit, Tx};
use rune_kit::shell::{self, PaneState};

use crate::inventory::Inventory;
use crate::mac::Reading;
use crate::map::{Item, Section};
use crate::place;
use crate::report::{DoctorRow, Status};
use crate::settings::{Editor, Settings};

mod about;
mod detail;
mod map;
mod settings;
mod style;

/// Runs the configured editor CLI with these arguments and returns once it
/// started. Given the app, it reports a later failure back through
/// [`Window::open_failed`]. A no-op in tests and renders.
pub type OpenFile = fn(&Editor, &[OsString], Option<AppHandle<Window>>) -> io::Result<()>;

/// Opens a URL or file with the system's `/usr/bin/open`.
pub type OpenExternal = fn(&OsStr);

pub const SIZE: (f32, f32) = (1100.0, 700.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 460.0);
pub const ABOUT_SIZE: (f32, f32) = (360.0, 356.0);
const EDIT_ERROR_HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Map,
    Settings,
    About,
}

impl Page {
    pub fn size(self, tab: SettingsTab) -> (f32, f32) {
        match self {
            Page::Map => SIZE,
            Page::Settings => tab.size(),
            Page::About => ABOUT_SIZE,
        }
    }

    pub fn min_size(self, tab: SettingsTab) -> (f32, f32) {
        match self {
            Page::Map => MIN_SIZE,
            Page::Settings | Page::About => self.size(tab),
        }
    }

    pub fn max_size(self, tab: SettingsTab) -> Option<(f32, f32)> {
        match self {
            Page::Map => None,
            Page::Settings | Page::About => Some(self.size(tab)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Notifications,
    Actions,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 3] = [
        SettingsTab::General,
        SettingsTab::Notifications,
        SettingsTab::Actions,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Notifications => "notifications",
            SettingsTab::Actions => "actions",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Notifications => "Notifications",
            SettingsTab::Actions => "Actions",
        }
    }

    /// The Settings window's size while this tab is shown; each tab's height
    /// fits its form, as the prototype's did.
    pub fn size(self) -> (f32, f32) {
        match self {
            SettingsTab::General => (560.0, 316.0),
            SettingsTab::Notifications => (560.0, 300.0),
            SettingsTab::Actions => (560.0, 380.0),
        }
    }
}

pub struct Window {
    pub checkout: PathBuf,
    pub settings: Settings,
    pub page: Page,
    pub settings_tab: SettingsTab,
    /// The `--log` file the About window's Log link opens, when given.
    pub log: Option<PathBuf>,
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
    /// The editor arguments last run for the selected Map item.
    pub last_opened: Option<Vec<OsString>>,
    /// Why that editor run failed, shown under the Map's open button.
    pub open_error: Option<String>,
    /// The editor arguments last run for the declaring settings file.
    pub last_edit: Option<Vec<OsString>>,
    /// Why editing the declaring file failed, shown under "Declared in dotfiles".
    pub edit_error: Option<String>,
    pub open_file: OpenFile,
    pub open_external: OpenExternal,
    /// The running app, to hide the Dock icon again when the window closes.
    pub app: Option<AppHandle<Window>>,
}

fn ignore_external(_: &OsStr) {}

impl Window {
    pub fn new(checkout: PathBuf, settings: Settings, open_file: OpenFile) -> Window {
        let mut window = Window {
            checkout,
            settings,
            page: Page::Map,
            settings_tab: SettingsTab::General,
            log: None,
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
            last_edit: None,
            edit_error: None,
            open_file,
            open_external: ignore_external,
            app: None,
        };
        window.rebuild();
        window
    }

    /// Shows a page, resizing the window for the Settings and About dialogs.
    pub fn show_page(&mut self, page: Page, tx: &mut Tx) {
        let changed = self.page != page;
        self.page = page;
        if changed {
            self.clear_open_state();
            self.clear_edit_state();
            self.apply_page_size(tx);
            tx.center_window();
        }
    }

    pub fn show_tab(&mut self, tab: SettingsTab, tx: &mut Tx) {
        let changed = self.settings_tab != tab;
        if changed {
            self.clear_edit_state();
        }
        self.settings_tab = tab;
        if changed && self.page == Page::Settings {
            self.apply_page_size(tx);
        }
    }

    fn page_size(&self) -> (f32, f32) {
        let (width, height) = self.page.size(self.settings_tab);
        if self.page == Page::Settings && self.edit_error.is_some() {
            (width, height + EDIT_ERROR_HEIGHT)
        } else {
            (width, height)
        }
    }

    fn apply_page_size(&self, tx: &mut Tx) {
        let size = self.page_size();
        let (min, max) = match self.page {
            Page::Map => (Some(MIN_SIZE), None),
            Page::Settings | Page::About => (Some(size), Some(size)),
        };
        tx.set_window_size_limits(min, max);
        tx.resize_window_instant(size);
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

    fn clear_edit_state(&mut self) {
        self.last_edit = None;
        self.edit_error = None;
    }

    fn set_edit_error(&mut self, error: Option<String>, tx: &mut Tx) {
        let layout_changed = self.edit_error.is_none() != error.is_none();
        self.edit_error = error;
        if layout_changed && self.page == Page::Settings {
            self.apply_page_size(tx);
        }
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
        let editor = self.settings.editor.clone();
        let Some(open) = self
            .selected_item()
            .and_then(|item| place::editor_args(&self.checkout, &item.origin, &editor))
        else {
            return;
        };
        self.open_error = (self.open_file)(&editor, &open.args, self.app.clone())
            .err()
            .map(|err| format!("{} did not start: {err}", editor.label_command()));
        self.last_opened = Some(open.args);
    }

    /// Opens the dotfiles file that declares macbar's settings.
    pub fn edit_declared(&mut self, tx: &mut Tx) {
        let editor = self.settings.editor.clone();
        let path = self.checkout.join(self.settings.declared_in.as_path());
        if !path.exists() {
            self.last_edit = None;
            self.set_edit_error(Some(format!("{} does not exist", path.display())), tx);
            return;
        }
        let args = place::file_args(path, None, &editor).args;
        let error = (self.open_file)(&editor, &args, self.app.clone())
            .err()
            .map(|err| format!("{} did not start: {err}", editor.label_command()));
        self.last_edit = Some(args);
        self.set_edit_error(error, tx);
    }

    /// Records that the editor with `args` failed after it started. A failure
    /// for a file no longer shown is dropped; returns whether it was shown.
    pub fn open_failed(&mut self, args: &[OsString], error: String, tx: &mut Tx) -> bool {
        if self.last_edit.as_deref() == Some(args) {
            self.set_edit_error(Some(error), tx);
            true
        } else if self.last_opened.as_deref() == Some(args) {
            self.open_error = Some(error);
            true
        } else {
            false
        }
    }

    fn query(&self) -> &str {
        self.query.text.trim()
    }
}

/// Closing the window leaves macbar in the menu bar, without a Dock icon.
pub fn closed(window: &mut Window, _: &mut Tx) {
    if let Some(app) = &window.app {
        app.set_dock_icon(false);
    }
}

/// ⌘Q and the Dock's Quit close the Map: macbar stays in the menu bar, and its
/// menu's Quit ends it. Logout, restart and shutdown still quit.
pub fn quit_request(_: &mut Window, reason: QuitReason, tx: &mut Tx) -> QuitResponse {
    if reason == QuitReason::User {
        tx.close_window();
        QuitResponse::Defer
    } else {
        QuitResponse::Quit
    }
}

pub fn on_key(window: &mut Window, event: &KeyEvent, tx: &mut Tx) -> bool {
    if event.is_command('w') {
        tx.close_window();
        return true;
    }
    if window.page != Page::Map {
        return false;
    }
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
    match window.page {
        Page::Map => map::view(window, cx),
        Page::Settings => settings::view(window, cx),
        Page::About => about::view(window, cx),
    }
}
