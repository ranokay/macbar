//! The Settings window, a Rune window of its own beside the Map. It shows what
//! the store holds and saves each change at once; an edit the store refuses
//! puts the old value back and says why.

use std::collections::BTreeMap;
use std::env;
use std::path::PathBuf;

use rune::{App, AppHandle, AppSpec, Chrome, Image, ImageCache, Tx, Waker, WindowOptions};
use rune_kit::{TimeFieldState, TimeValue};
use rune_notify::Permission;

use crate::about;
use crate::dock::Dock;
use crate::launch::{self, Failed, OpenFile};
use crate::native;
use crate::settings::{NonEmpty, Preferences, QuietHours, TimeOfDay};
use crate::store::SettingsStore;
use crate::window;

mod view;

pub use view::view;

/// The width every pane has; the height follows the pane.
pub const WIDTH: f32 = 480.0;
const ICON: f32 = 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pane {
    #[default]
    General,
    Notifications,
}

impl Pane {
    pub const ALL: [Pane; 2] = [Pane::General, Pane::Notifications];

    pub fn title(self) -> &'static str {
        match self {
            Pane::General => "General",
            Pane::Notifications => "Notifications",
        }
    }
}

pub struct SettingsWindow {
    store: SettingsStore,
    open_file: OpenFile,
    /// The running app, to report an editor failure that happens after start.
    pub app: Option<AppHandle<SettingsWindow>>,
    /// The Dock icon owner, told when the window closes.
    pub dock: Option<Dock>,
    /// Runs after an edit, saved or refused.
    pub changed: Option<Box<dyn Fn()>>,
    pub pane: Pane,
    /// macOS shows none of macbar's notifications.
    pub notifications_off: bool,
    /// The directory a path shows as `~`.
    pub home: Option<PathBuf>,
    /// What the controls show, and what an edit starts from.
    preferences: Preferences,
    /// Why the file cannot be used. The controls are disabled while it is set,
    /// so an edit never replaces a file macbar could not read.
    problem: Option<String>,
    /// Why the last edit was not saved.
    not_saved: Option<String>,
    /// Why the file did not open in the editor.
    not_opened: Option<String>,
    quiet_from: TimeFieldState,
    quiet_to: TimeFieldState,
    icons: Option<Icons>,
}

/// The icons of the declared terminals and editors, by bundle ID.
struct Icons {
    images: BTreeMap<String, Image>,
    _cache: ImageCache,
}

impl SettingsWindow {
    pub fn new(store: SettingsStore, open_file: OpenFile) -> SettingsWindow {
        let mut window = SettingsWindow {
            store,
            open_file,
            app: None,
            dock: None,
            changed: None,
            pane: Pane::default(),
            notifications_off: false,
            home: env::home_dir(),
            preferences: Preferences::default(),
            problem: None,
            not_saved: None,
            not_opened: None,
            quiet_from: TimeFieldState::default(),
            quiet_to: TimeFieldState::default(),
            icons: None,
        };
        window.read();
        window.set_times();
        window
    }

    /// Takes what the store holds now.
    fn read(&mut self) {
        let (settings, problem) = self.store.state();
        self.preferences = settings.preferences().clone();
        self.problem = problem;
    }

    fn set_times(&mut self) {
        let QuietHours { from, to, .. } = self.preferences.notify.quiet_hours;
        set_time(&mut self.quiet_from, from);
        set_time(&mut self.quiet_to, to);
    }

    /// Shows what the store holds now, without an error about what it held. A
    /// half-typed time stays unless the quiet hours themselves changed.
    pub fn refresh(&mut self) {
        let shown = self.preferences.notify.quiet_hours;
        self.read();
        if self.preferences.notify.quiet_hours != shown {
            self.set_times();
        }
        self.not_saved = None;
    }

    /// Shows the window's contents afresh, as it opens.
    fn reset(&mut self) {
        self.refresh();
        self.set_times();
        self.not_opened = None;
    }

    /// Saves one change and shows what the store then holds.
    pub fn edit(&mut self, change: impl FnOnce(&mut Preferences)) {
        let mut edited = self.preferences.clone();
        change(&mut edited);
        self.not_saved = self.store.apply(&self.preferences, edited).err();
        self.not_opened = None;
        self.read();
        self.set_times();
        if let Some(changed) = &self.changed {
            changed();
        }
    }

    fn edit_time(&mut self, time: Option<TimeValue>, set: fn(&mut QuietHours, TimeOfDay)) {
        if let Some(time) = time.and_then(|time| TimeOfDay::new(time.hour(), time.minute())) {
            self.edit(|preferences| set(&mut preferences.notify.quiet_hours, time));
        }
    }

    pub fn show_pane(&mut self, pane: Pane, tx: &mut Tx) {
        self.pane = pane;
        tx.set_title(pane.title());
    }

    /// Opens the preferences file in the chosen editor.
    fn open_preferences(&mut self) {
        let settings = self.store.current();
        let app = self.app.clone();
        let failed: Failed = Box::new(move |error| {
            if let Some(app) = app {
                app.update(move |window, _| window.not_opened = Some(error));
            }
        });
        let args = settings.editor().args(self.store.path(), None);
        let started = (self.open_file)(settings.editor_name(), settings.editor(), &args, failed);
        self.not_opened = started.err();
    }

    /// The preferences file, as the window names it.
    fn file(&self) -> String {
        about::abbreviate_home(self.store.path(), self.home.as_deref())
    }

    /// Reads the icons of the declared apps; `wait` for them in a render.
    pub fn load_icons(&mut self, waker: Waker, wait: bool) {
        let cache = ImageCache::new(waker);
        let settings = self.store.current();
        let declared = settings.declared();
        let terminals = declared
            .terminals
            .values()
            .map(|terminal| &terminal.bundle_id);
        let editors = declared.editors.values().map(|editor| &editor.bundle_id);
        let images: BTreeMap<String, Image> = terminals
            .chain(editors)
            .filter_map(|id| {
                let path = native::app_path(id.as_str())?;
                Some((id.to_string(), cache.app_icon(path, ICON)))
            })
            .collect();
        if wait {
            for image in images.values() {
                image.wait().ok();
            }
        }
        self.icons = Some(Icons {
            images,
            _cache: cache,
        });
    }

    fn icon(&self, bundle_id: &NonEmpty) -> Option<&Image> {
        self.icons.as_ref()?.images.get(bundle_id.as_str())
    }
}

/// Leaves a time that is already shown alone, so typing is not interrupted.
fn set_time(field: &mut TimeFieldState, time: TimeOfDay) {
    let value = TimeValue::hm(time.hour(), time.minute());
    if field.value() != value {
        field.set_value(value);
    }
}

/// The window as Rune runs it, without the state: `App::init` gives it one.
pub fn app(scenes: Scenes) -> App<SettingsWindow> {
    App::new(AppSpec {
        scenes,
        families: window::FONTS,
        setup: Some(|window, waker| window.load_icons(waker, false)),
        ..AppSpec::new(Pane::default().title(), (WIDTH, 400.0), blank, view)
    })
    .fit_content_height()
    .window_options(WindowOptions::default().resizable(false))
    .chrome(Chrome {
        full_size_content: true,
        traffic_lights: None,
        drag_regions: true,
    })
    .on_close(|window, _| {
        if let Some(dock) = &window.dock {
            dock.settings_closed();
        }
    })
}

/// Named states for renders, as [`AppSpec`] takes them.
pub type Scenes = &'static [(&'static str, fn(&mut SettingsWindow))];

/// `AppSpec` needs a plain `init`; `App::init` replaces it with the real one.
fn blank() -> SettingsWindow {
    SettingsWindow::new(SettingsStore::defaults(), launch::open_in_editor)
}

/// Opens the window, or brings it to the front, with macOS's current answer
/// about notifications.
pub fn show(app: &AppHandle<SettingsWindow>) {
    app.update(|window, _| window.reset());
    app.open();
    let app = app.clone();
    rune_notify::permission(move |permission| show_permission(&app, permission));
}

/// Keeps the notice about notifications that macOS does not show up to date.
pub fn watch_permission(app: AppHandle<SettingsWindow>) {
    rune_notify::on_permission_change(move |permission| show_permission(&app, permission));
}

fn show_permission(app: &AppHandle<SettingsWindow>, permission: Permission) {
    let off = permission == Permission::Denied;
    app.update_if(move |window, _| std::mem::replace(&mut window.notifications_off, off) != off);
}
