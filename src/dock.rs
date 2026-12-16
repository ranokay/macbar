//! The Dock icon is shown while the Map or the Settings window is open and
//! hidden while neither is.

use std::sync::{Arc, Mutex, PoisonError};

use rune::AppHandle;

use crate::window::Window;

#[derive(Clone)]
pub struct Dock {
    app: AppHandle<Window>,
    open: Arc<Mutex<Open>>,
}

#[derive(Default)]
struct Open {
    map: bool,
    settings: bool,
}

impl Dock {
    pub fn new(app: AppHandle<Window>) -> Dock {
        Dock {
            app,
            open: Arc::default(),
        }
    }

    pub fn map_opened(&self) {
        self.set(|open| open.map = true);
    }

    pub fn map_closed(&self) {
        self.set(|open| open.map = false);
    }

    pub fn settings_opened(&self) {
        self.set(|open| open.settings = true);
    }

    pub fn settings_closed(&self) {
        self.set(|open| open.settings = false);
    }

    fn set(&self, change: impl FnOnce(&mut Open)) {
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let before = open.map || open.settings;
        change(&mut open);
        let after = open.map || open.settings;
        // Queued under the lock, so two threads cannot ask in the wrong order.
        if before != after {
            self.app.set_dock_icon(after);
        }
    }
}
