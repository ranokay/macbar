use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use macbar::icon;
use macbar::mac::{Failure, Mac, Reading, Subcommand};
use macbar::menu::{self, Action, Entry};
use macbar::place;
use macbar::report::{DoctorRow, Status, Updates};
use macbar::schedule::{Due, Observation, Schedule};
use macbar::signals::{Light, Signals};
use macbar::window::{self, Window};
use rune::{App, AppHandle, AppSpec, Chrome, Tray, TrayEvent, TrayIcon, TrayItem, TraySpec};
use rune_notify::Notification;

const TICK: Duration = Duration::from_secs(5);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);
const RUNNING_SYSTEM: &str = "/run/current-system";
const USAGE: &str = "usage: macbar --mac <path to mac> --checkout <dotfiles checkout>";

enum Message {
    CheckNow,
    Local(Reading<Status>, Reading<Vec<DoctorRow>>),
    Updates(Reading<Updates>),
}

type Shared<T> = Arc<Mutex<T>>;

fn main() -> ExitCode {
    let mac = match parse(std::env::args().skip(1)) {
        Ok(Some(mac)) => mac,
        Ok(None) => {
            println!("macbar {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Err(message) => {
            eprintln!("macbar: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let app = App::new(AppSpec {
        min_size: Some(window::MIN_SIZE),
        on_key: Some(window::on_key),
        ..AppSpec::new("Macbar", window::SIZE, blank, window::view)
    });
    let handle = app.handle();
    let checkout = mac.checkout.clone();
    let app = app
        .init(move || {
            let mut state = Window::new(checkout, open_in_code);
            state.app = Some(handle);
            state
        })
        .args(Vec::<String>::new())
        .windowless()
        .accessory()
        // The traffic lights sit centred on the toolbar inside the framed pane.
        .chrome(Chrome {
            full_size_content: true,
            traffic_lights: Some((16.0, 25.0)),
            drag_regions: true,
        })
        .on_close(window::closed)
        .on_quit_request_with_reason(window::quit_request);
    let signals: Shared<Signals> = Arc::default();
    let tray: Shared<Option<Tray>> = Arc::default();
    let (sender, receiver) = mpsc::channel();
    let spec = TraySpec::new("com.ranokay.macbar", "macbar", tray_icon(Light::CantTell))
        .tooltip(signals_of(&signals).summary())
        .menu(tray_menu(&menu::build(
            &signals_of(&signals),
            SystemTime::now(),
        )))
        .menu_on_primary_click(true);
    let handler = {
        let signals = Arc::clone(&signals);
        let tray = Arc::clone(&tray);
        let app = app.handle();
        let sender = sender.clone();
        let mac = mac.clone();
        move |event| match event {
            TrayEvent::MenuOpened => {
                let entries = menu::build(&signals_of(&signals), SystemTime::now());
                if let Some(tray) = tray.lock().unwrap_or_else(PoisonError::into_inner).as_ref() {
                    tray.set_menu(tray_menu(&entries));
                }
            }
            TrayEvent::Menu(id) => match Action::from_id(&id) {
                Some(Action::Open(url)) => open(url),
                Some(Action::CheckNow) => {
                    if sender.send(Message::CheckNow).is_err() {
                        eprintln!("macbar: the refresh thread has stopped");
                    }
                }
                Some(Action::OpenMap) => open_map(&app, &mac, &signals),
                Some(Action::Quit) => app.quit(),
                None => eprintln!("macbar: no action for menu item {id}"),
            },
            _ => {}
        }
    };
    match Tray::new(spec, handler) {
        Ok(created) => *tray.lock().unwrap_or_else(PoisonError::into_inner) = Some(created),
        Err(err) => {
            eprintln!("macbar: the menu bar item could not be created: {err}");
            return ExitCode::FAILURE;
        }
    }
    if rune_notify::available() {
        rune_notify::request_permission(|permission| {
            eprintln!("macbar: notification permission {permission:?}");
        });
    } else {
        eprintln!("macbar: notifications need macbar to run from its app bundle");
    }
    {
        let signals = Arc::clone(&signals);
        let tray = Arc::clone(&tray);
        let app = app.handle();
        thread::spawn(move || refresh(mac, signals, tray, app, sender, receiver));
    }
    app.run();
    drop(tray.lock().unwrap_or_else(PoisonError::into_inner).take());
    ExitCode::SUCCESS
}

fn parse(args: impl Iterator<Item = String>) -> Result<Option<Mac>, String> {
    let mut program = None;
    let mut checkout = None;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" => return Ok(None),
            "--mac" => program = args.next().map(PathBuf::from),
            "--checkout" => checkout = args.next().map(PathBuf::from),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(Some(Mac {
        program: program.ok_or("--mac is required")?,
        checkout: checkout.ok_or("--checkout is required")?,
        timeout: COMMAND_TIMEOUT,
    }))
}

/// `AppSpec` needs a plain `init`; `App::init` replaces it with the real one.
fn blank() -> Window {
    Window::new(PathBuf::new(), open_in_code)
}

/// Shows the Map with a Dock icon while it is open, and reads the inventory
/// again so it describes the generation that is running now.
fn open_map(app: &AppHandle<Window>, mac: &Mac, signals: &Shared<Signals>) {
    app.set_dock_icon(true);
    app.open();
    sync_window(app, signals);
    let app = app.clone();
    let mac = mac.clone();
    thread::spawn(move || {
        let inventory = mac.inventory().map(|mut inventory| {
            place::resolve_lines(&mut inventory, &mac.checkout);
            inventory
        });
        report(Subcommand::Inventory, &inventory);
        app.update(move |window, _| window.set_inventory(inventory));
    });
}

/// Gives the Map the latest status and doctor readings. The update reads the
/// shared signals when it runs, not when it is queued, so an update queued
/// earlier can never put back an older reading.
fn sync_window(app: &AppHandle<Window>, signals: &Shared<Signals>) {
    let signals = Arc::clone(signals);
    app.update_if(move |window, _| {
        let current = signals_of(&signals);
        window.set_signals(current.status, current.doctor)
    });
}

fn signals_of(signals: &Shared<Signals>) -> Signals {
    signals
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn refresh(
    mac: Mac,
    signals: Shared<Signals>,
    tray: Shared<Option<Tray>>,
    app: AppHandle<Window>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
) {
    let mut schedule = Schedule::default();
    let mut running = Due::default();
    let mut shown = Shown::default();
    loop {
        match receiver.recv_timeout(TICK) {
            Ok(Message::CheckNow) => schedule.check_now(),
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
                sync_window(&app, &signals);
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
        schedule.observe(observe(&mac.checkout));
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
        show(&current, &mut shown, &tray, &app);
    }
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

fn send(sender: &Sender<Message>, message: Message) {
    if sender.send(message).is_err() {
        eprintln!("macbar: the refresh thread has stopped");
    }
}

fn observe(checkout: &Path) -> Observation {
    Observation {
        wall: SystemTime::now(),
        awake: Instant::now(),
        system: std::fs::read_link(RUNNING_SYSTEM).ok(),
        head: macbar::git::head(checkout),
    }
}

#[derive(Default)]
struct Shown {
    light: Option<Light>,
    summary: String,
}

fn show(
    signals: &Signals,
    shown: &mut Shown,
    shared: &Shared<Option<Tray>>,
    app: &AppHandle<Window>,
) {
    let light = signals.light();
    let summary = signals.summary();
    let guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(tray) = guard.as_ref() else {
        return;
    };
    if shown.summary != summary {
        eprintln!("macbar: {summary}");
        tray.set_tooltip(&summary);
    }
    if shown.light != Some(light) {
        if let Err(err) = tray.set_icon(tray_icon(light)) {
            eprintln!("macbar: the icon could not change: {err}");
        }
        tray.set_accessibility_label(format!("macbar: {}", light.title()));
        if light == Light::Problem {
            notify(signals);
        }
        log_position(shared, app);
    }
    tray.set_menu(tray_menu(&menu::build(signals, SystemTime::now())));
    *shown = Shown {
        light: Some(light),
        summary,
    };
}

fn log_position(shared: &Shared<Option<Tray>>, app: &AppHandle<Window>) {
    let shared = Arc::clone(shared);
    app.update_if(move |_, _| {
        let guard = shared.lock().unwrap_or_else(PoisonError::into_inner);
        match guard.as_ref().and_then(Tray::rect) {
            Some([x, y, width, height]) => {
                eprintln!("macbar: menu bar item at {x},{y} size {width}x{height}");
            }
            None => eprintln!("macbar: menu bar item position unknown"),
        }
        false
    });
}

fn notify(signals: &Signals) {
    if !rune_notify::available() {
        return;
    }
    let body = signals.reasons().join(", ");
    let notification =
        Notification::new("macbar-problem", "Your Mac needs attention").body(body.clone());
    if rune_notify::post(&notification) {
        eprintln!("macbar: notified: {body}");
    } else {
        eprintln!("macbar: the problem notification was not posted");
    }
}

/// Runs VS Code's `code`, which the dotfiles put on the agent's PATH. A
/// missing `code` fails here; one that exits non-zero is reported to the
/// window when it does, so the UI never waits on it.
fn open_in_code(args: &[OsString], app: Option<AppHandle<Window>>) -> io::Result<()> {
    let mut child = Command::new("code")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()?;
    let args = args.to_vec();
    thread::spawn(move || {
        let error = match child.wait() {
            Ok(status) if status.success() => return,
            Ok(status) => format!("VS Code's code failed: {status}"),
            Err(err) => format!("VS Code's code failed: {err}"),
        };
        eprintln!("macbar: {error}");
        if let Some(app) = app {
            app.update_if(move |window, _| window.open_failed(&args, error));
        }
    });
    Ok(())
}

fn open(url: String) {
    thread::spawn(
        move || match Command::new("/usr/bin/open").arg(&url).status() {
            Ok(status) if status.success() => {}
            Ok(status) => eprintln!("macbar: opening {url} failed: {status}"),
            Err(err) => eprintln!("macbar: opening {url} failed: {err}"),
        },
    );
}

fn tray_icon(light: Light) -> TrayIcon {
    let glyph = icon::glyph(light);
    TrayIcon::rgba(icon::SIZE, icon::SIZE, glyph.rgba).template(glyph.template)
}

fn tray_menu(entries: &[Entry]) -> Vec<TrayItem> {
    items(entries, "info")
}

fn items(entries: &[Entry], path: &str) -> Vec<TrayItem> {
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| match entry {
            Entry::Info(label) => TrayItem::action(format!("{path}.{index}"), label).enabled(false),
            Entry::Action {
                action,
                label,
                enabled,
            } => TrayItem::action(action.id(), label).enabled(*enabled),
            Entry::Submenu { label, entries } => {
                TrayItem::submenu(label, items(entries, &format!("{path}.{index}")))
            }
            Entry::Separator => TrayItem::Separator,
        })
        .collect()
}
