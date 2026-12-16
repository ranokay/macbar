//! The refresh thread: reads `mac`, applies the live settings, draws the menu
//! bar item and tells the open windows what changed.

use std::path::Path;
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use rune::AppHandle;
use rune_notify::Notification;

use crate::clock;
use crate::dock::Dock;
use crate::mac::{Failure, Mac, Reading, Subcommand};
use crate::menu::{self, Entry};
use crate::notify::Notifier;
use crate::place;
use crate::report::{DoctorRow, Status, Updates};
use crate::schedule::{Due, Observation, Schedule};
use crate::settings::IconStyle;
use crate::settings_window::SettingsWindow;
use crate::signals::{Light, Signals};
use crate::status_item::StatusItem;
use crate::store::SettingsStore;
use crate::window::Window;

pub type SharedSignals = Arc<Mutex<Signals>>;

const TICK: Duration = Duration::from_secs(5);
const RUNNING_SYSTEM: &str = "/run/current-system";

pub enum Message {
    CheckNow,
    SettingsChanged,
    Local(Reading<Status>, Reading<Vec<DoctorRow>>),
    Updates(Reading<Updates>),
}

/// Shows the Map with a Dock icon while it is open. The Map reads the
/// inventory again so it describes the generation that is running now.
pub fn open_map(app: &AppHandle<Window>, mac: &Mac, signals: &SharedSignals, dock: &Dock) {
    dock.map_opened();
    app.open();
    sync_window(app, signals);
    let app = app.clone();
    let mac = mac.clone();
    thread::spawn(move || {
        read_inventory(&mac, |inventory| {
            app.update(move |window, _| window.set_inventory(inventory));
        });
    });
}

/// The running windows, which the refresh thread keeps up to date.
pub struct Windows {
    pub map: AppHandle<Window>,
    pub settings: AppHandle<SettingsWindow>,
}

pub fn run(
    mac: Mac,
    store: SettingsStore,
    signals: SharedSignals,
    status: StatusItem,
    windows: Windows,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
) {
    let initial = store.current();
    let mut schedule = Schedule::new(
        initial.preferences().checks.mac_minutes.duration(),
        initial.preferences().checks.github_minutes.duration(),
    );
    let mut notifier = Notifier::new(initial.preferences().notify);
    let mut running = Due::default();
    let mut shown = Shown::default();
    let mut system = None;
    loop {
        let mut edited = false;
        match receiver.recv_timeout(TICK) {
            Ok(Message::CheckNow) => schedule.check_now(),
            Ok(Message::SettingsChanged) => edited = true,
            Ok(Message::Local(status, doctor)) => {
                running.local = false;
                report(Subcommand::Status, &status);
                report(Subcommand::Doctor, &doctor);
                {
                    let mut signals = signals.lock().unwrap_or_else(PoisonError::into_inner);
                    signals.status = Some(status);
                    signals.doctor = Some(doctor);
                    signals.checked_at = Some(SystemTime::now());
                }
                sync_window(&windows.map, &signals);
            }
            Ok(Message::Updates(updates)) => {
                running.updates = false;
                report(Subcommand::Updates, &updates);
                signals
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .updates = Some(updates);
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let reread = store.reread();
        if reread {
            windows.settings.update(|window, _| window.refresh());
        }
        if edited || reread {
            windows.map.update_if(|window, _| window.has_shown());
        }
        let settings = store.current();
        let preferences = settings.preferences();
        schedule.set_intervals(
            preferences.checks.mac_minutes.duration(),
            preferences.checks.github_minutes.duration(),
        );
        notifier.set_config(preferences.notify);
        let observation = observe(&mac.checkout);
        if system.is_some() && system != observation.system {
            reload_map(&windows.map, &mac);
        }
        system.clone_from(&observation.system);
        schedule.observe(observation);
        let start = schedule.start(running, SystemTime::now());
        if start.local {
            running.local = true;
            let mac = mac.clone();
            let sender = sender.clone();
            thread::spawn(move || {
                let (status, doctor) = thread::scope(|scope| {
                    let status = scope.spawn(|| mac.status());
                    let doctor = scope.spawn(|| mac.doctor());
                    (
                        joined(status.join(), Subcommand::Status),
                        joined(doctor.join(), Subcommand::Doctor),
                    )
                });
                send(&sender, Message::Local(status, doctor));
            });
        }
        if start.updates {
            running.updates = true;
            let mac = mac.clone();
            let sender = sender.clone();
            thread::spawn(move || {
                let updates = thread::scope(|scope| scope.spawn(|| mac.updates()).join());
                send(
                    &sender,
                    Message::Updates(joined(updates, Subcommand::Updates)),
                );
            });
        }
        let current = {
            let mut signals = signals.lock().unwrap_or_else(PoisonError::into_inner);
            signals.checking = running.local || running.updates;
            signals.clone()
        };
        show(&current, &mut shown, &mut notifier, &status, &settings);
    }
}

/// After an activation the Map describes the new generation: a Map that has
/// read the inventory reads it again; one never opened waits for its open.
fn reload_map(app: &AppHandle<Window>, mac: &Mac) {
    let app = app.clone();
    let mac = mac.clone();
    thread::spawn(move || {
        read_inventory(&mac, |inventory| {
            app.update_if(move |window, _| {
                let shown = window.has_shown();
                if shown {
                    window.set_inventory(inventory);
                }
                shown
            });
        });
    });
}

fn read_inventory(mac: &Mac, show: impl FnOnce(Reading<crate::inventory::Inventory>)) {
    // Opening the Map and a new generation can both read it at once; taking
    // turns, the reading that started last is also the one shown last.
    static TURN: Mutex<()> = Mutex::new(());
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let inventory = mac.inventory().map(|mut inventory| {
        place::resolve_lines(&mut inventory, &mac.checkout);
        inventory
    });
    report(Subcommand::Inventory, &inventory);
    show(inventory);
}

/// Gives the window the latest status and doctor readings. The update reads the
/// shared signals when it runs, not when it is queued, so an update queued
/// earlier can never put back an older reading.
fn sync_window(app: &AppHandle<Window>, signals: &SharedSignals) {
    let signals = Arc::clone(signals);
    app.update_if(move |window, _| {
        let current = signals_of(&signals);
        window.set_signals(current.status, current.doctor)
    });
}

pub fn signals_of(signals: &SharedSignals) -> Signals {
    signals
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn report<T>(subcommand: Subcommand, reading: &Reading<T>) {
    match reading {
        Ok(_) => eprintln!("macbar: read mac {}", subcommand.name()),
        Err(failure) => eprintln!(
            "macbar: mac {} failed: {}",
            subcommand.name(),
            failure.reason
        ),
    }
}

fn joined<T>(result: thread::Result<Reading<T>>, subcommand: Subcommand) -> Reading<T> {
    result.unwrap_or_else(|_| {
        Err(Failure {
            subcommand,
            reason: "reading it panicked".to_owned(),
        })
    })
}

pub fn send(sender: &Sender<Message>, message: Message) {
    if sender.send(message).is_err() {
        eprintln!("macbar: the refresh thread has stopped");
    }
}

fn observe(checkout: &Path) -> Observation {
    Observation {
        wall: SystemTime::now(),
        awake: Instant::now(),
        system: std::fs::read_link(RUNNING_SYSTEM).ok(),
        head: crate::git::head(checkout),
    }
}

#[derive(Default)]
struct Shown {
    icon: Option<(Light, IconStyle)>,
    summary: String,
    /// The menu as last built, so an open menu is rebuilt only when it changes.
    entries: Vec<Entry>,
}

fn show(
    signals: &Signals,
    shown: &mut Shown,
    notifier: &mut Notifier,
    status: &StatusItem,
    settings: &crate::settings::Settings,
) {
    let light = signals.light();
    let icon = (light, settings.preferences().icon);
    let summary = signals.summary();
    if shown.summary != summary {
        eprintln!("macbar: {summary}");
        status.set_tooltip(summary.clone());
    }
    if shown.icon != Some(icon) {
        status.set_icon(light, icon.1);
    }
    let at = clock::local_time(SystemTime::now());
    for notice in notifier.observe(signals, at) {
        post(notice.id, notice.title, &notice.body);
    }
    let entries = menu::build(signals, settings, SystemTime::now());
    if shown.entries != entries {
        status.refresh_menu();
    }
    *shown = Shown {
        icon: Some(icon),
        summary,
        entries,
    };
}

pub fn post(id: &str, title: &str, body: &str) {
    if !rune_notify::available() {
        return;
    }
    let notification = Notification::new(id, title).body(body);
    if rune_notify::post(&notification) {
        eprintln!("macbar: notified: {body}");
    } else {
        eprintln!("macbar: the {id} notification was not posted");
    }
}
