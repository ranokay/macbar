use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use macbar::clock;
use macbar::mac::{self, Failure, Mac, Reading, Subcommand};
use macbar::menu::{self, Action, Entry};
use macbar::notify::Notifier;
use macbar::place;
use macbar::report::{DoctorRow, Status, Updates};
use macbar::schedule::{Due, Observation, Schedule};
use macbar::settings::{ClickOpens, Editor, Launch, Notify, Settings};
use macbar::signals::{Light, Signals};
use macbar::status_item::StatusItem;
use macbar::window::{self, Page, Window};
use rune::{App, AppHandle, AppSpec, Chrome, PrewarmEffects};
use rune_notify::Notification;

const TICK: Duration = Duration::from_secs(5);
const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);
const RUNNING_SYSTEM: &str = "/run/current-system";
const USAGE: &str = "usage: macbar --mac <path to mac> --checkout <dotfiles checkout> [--settings <settings.json>] [--log <stderr log>]
       macbar --check-settings <settings.json>
see docs/settings.md";

enum Invocation {
    Version,
    CheckSettings(PathBuf),
    Run {
        mac: Mac,
        log: Option<PathBuf>,
        settings: Box<Settings>,
    },
}

enum Message {
    CheckNow,
    Local(Reading<Status>, Reading<Vec<DoctorRow>>),
    Updates(Reading<Updates>),
}

type Shared<T> = Arc<Mutex<T>>;

fn main() -> ExitCode {
    let command = match parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("macbar: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let (mac, log, settings) = match command {
        Invocation::Version => {
            println!("macbar {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Invocation::CheckSettings(path) => match Settings::load(&path) {
            Ok(_) => {
                println!("ok");
                return ExitCode::SUCCESS;
            }
            Err(message) => {
                eprintln!("{message}");
                return ExitCode::from(2);
            }
        },
        Invocation::Run { mac, log, settings } => (mac, log, *settings),
    };
    if let Some(log) = &log {
        rotate(log);
    }
    let app = App::new(AppSpec {
        min_size: Some(window::MIN_SIZE),
        on_key: Some(window::on_key),
        ..AppSpec::new("Macbar", window::SIZE, blank, window::view)
    });
    let handle = app.handle();
    let checkout = mac.checkout.clone();
    let init_handle = handle.clone();
    let init_settings = settings.clone();
    let init_log = log.clone();
    let app = app
        .init(move || {
            let mut state = Window::new(checkout.clone(), init_settings.clone(), open_in_editor);
            state.app = Some(init_handle.clone());
            state.log = init_log.clone();
            state.open_external = open_external;
            state
        })
        .args(Vec::<String>::new())
        .windowless()
        .accessory()
        // WA-008: Rune's implicit default enter/exit fade paints the swapped Settings
        // panes as layers without registering LAYER_EFFECTS_HOOK. Prewarming ISOLATION
        // registers the hook; without it switching tabs panics in debug builds.
        .prewarm_effects(PrewarmEffects::ISOLATION)
        // The traffic lights sit centred on the toolbar inside the framed pane.
        .chrome(Chrome {
            full_size_content: true,
            traffic_lights: Some((16.0, 25.0)),
            drag_regions: true,
        })
        .on_close(window::closed)
        .on_quit_request_with_reason(window::quit_request);
    let signals: Shared<Signals> = Arc::default();
    let (sender, receiver) = mpsc::channel();
    let action_notify = settings.notify;
    let on_action: Arc<dyn Fn(Action) + Send + Sync> = {
        let signals = Arc::clone(&signals);
        let app = handle.clone();
        let sender = sender.clone();
        let mac = mac.clone();
        Arc::new(move |action: Action| match action {
            Action::Open(url) => open_background(OsString::from(url)),
            Action::Terminal { command, launch } => start_terminal(command, launch, action_notify),
            Action::CheckNow => {
                if sender.send(Message::CheckNow).is_err() {
                    eprintln!("macbar: the refresh thread has stopped");
                }
            }
            Action::OpenMap => open_page(&app, &mac, &signals, Page::Map),
            Action::OpenSettings => open_page(&app, &mac, &signals, Page::Settings),
            Action::OpenAbout => open_page(&app, &mac, &signals, Page::About),
            Action::Quit => app.quit(),
        })
    };
    let status = match StatusItem::new(Arc::clone(&signals), settings.clone(), on_action) {
        Ok(item) => item,
        Err(err) => {
            eprintln!("macbar: the menu bar item could not be created: {err}");
            return ExitCode::FAILURE;
        }
    };
    if rune_notify::available() {
        // A click opens the Map or pops the menu open, as the settings declare.
        let app = handle.clone();
        let mac = mac.clone();
        let signals = Arc::clone(&signals);
        let click_settings = settings.clone();
        let click_status = status;
        rune_notify::on_click(move |_| match click_settings.notify.click_opens {
            ClickOpens::Map => open_page(&app, &mac, &signals, Page::Map),
            ClickOpens::Menu => click_status.open_menu(),
        });
        rune_notify::request_permission(|permission| {
            eprintln!("macbar: notification permission {permission:?}");
        });
    } else {
        eprintln!("macbar: notifications need macbar to run from its app bundle");
    }
    {
        let signals = Arc::clone(&signals);
        let app = handle.clone();
        let refresh_settings = settings.clone();
        thread::spawn(move || {
            refresh(
                mac,
                refresh_settings,
                signals,
                status,
                app,
                sender,
                receiver,
            )
        });
    }
    app.run();
    status.remove();
    ExitCode::SUCCESS
}

fn path_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    args.next()
        .map(PathBuf::from)
        .ok_or_else(|| format!("{flag} needs a path"))
}

fn parse(args: impl Iterator<Item = String>) -> Result<Invocation, String> {
    let mut program = None;
    let mut checkout = None;
    let mut log = None;
    let mut settings_path = None;
    let mut check_settings = None;
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--version" => return Ok(Invocation::Version),
            "--mac" => program = Some(path_arg(&mut args, "--mac")?),
            "--checkout" => checkout = Some(path_arg(&mut args, "--checkout")?),
            "--log" => log = Some(path_arg(&mut args, "--log")?),
            "--settings" => settings_path = Some(path_arg(&mut args, "--settings")?),
            "--check-settings" => check_settings = Some(path_arg(&mut args, "--check-settings")?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if let Some(path) = check_settings {
        if program.is_some() || checkout.is_some() || log.is_some() || settings_path.is_some() {
            return Err("--check-settings cannot be combined with other arguments".to_owned());
        }
        return Ok(Invocation::CheckSettings(path));
    }
    let mac = Mac {
        program: program.ok_or("--mac is required")?,
        checkout: checkout.ok_or("--checkout is required")?,
        timeout: COMMAND_TIMEOUT,
    };
    let settings = match settings_path {
        Some(path) => Settings::load(&path)?,
        None => Settings::default(),
    };
    Ok(Invocation::Run {
        mac,
        log,
        settings: Box::new(settings),
    })
}

/// Copies the last run's log to `<log>.1` and empties the log in place, so a
/// crash survives the restart that follows it and neither file grows past
/// one run. launchd holds the log open for appending, so a rename would leave
/// launchd writing to the old file.
fn rotate(log: &Path) {
    let Ok(meta) = fs::metadata(log) else {
        return;
    };
    if meta.len() == 0 {
        return;
    }
    let mut old = log.as_os_str().to_owned();
    old.push(".1");
    let result =
        fs::copy(log, &old).and_then(|_| fs::OpenOptions::new().write(true).open(log)?.set_len(0));
    if let Err(err) = result {
        eprintln!("macbar: rotating {} failed: {err}", log.display());
    }
}

/// `AppSpec` needs a plain `init`; `App::init` replaces it with the real one.
fn blank() -> Window {
    Window::new(PathBuf::new(), Settings::default(), open_in_editor)
}

/// Shows a page with a Dock icon while it is open. The Map reads the inventory
/// again so it describes the generation that is running now.
fn open_page(app: &AppHandle<Window>, mac: &Mac, signals: &Shared<Signals>, page: Page) {
    app.set_dock_icon(true);
    app.open();
    sync_window(app, signals);
    app.update(move |window, tx| window.show_page(page, tx));
    if page == Page::Map {
        let app = app.clone();
        let mac = mac.clone();
        thread::spawn(move || {
            let inventory = read_inventory(&mac);
            app.update(move |window, _| window.set_inventory(inventory));
        });
    }
}

/// After an activation the Map describes the new generation: a Map that has
/// read the inventory reads it again; one never opened waits for its open.
fn reload_map(app: &AppHandle<Window>, mac: &Mac) {
    let app = app.clone();
    let mac = mac.clone();
    thread::spawn(move || {
        let inventory = read_inventory(&mac);
        app.update_if(move |window, _| {
            let shown = window.inventory.is_some();
            if shown {
                window.set_inventory(inventory);
            }
            shown
        });
    });
}

fn read_inventory(mac: &Mac) -> Reading<macbar::inventory::Inventory> {
    let inventory = mac.inventory().map(|mut inventory| {
        place::resolve_lines(&mut inventory, &mac.checkout);
        inventory
    });
    report(Subcommand::Inventory, &inventory);
    inventory
}

/// Gives the window the latest status and doctor readings. The update reads the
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
    settings: Settings,
    signals: Shared<Signals>,
    status: StatusItem,
    app: AppHandle<Window>,
    sender: Sender<Message>,
    receiver: Receiver<Message>,
) {
    let mut schedule = Schedule::new(
        settings.checks.mac_minutes.duration(),
        settings.checks.github_minutes.duration(),
    );
    let mut notifier = Notifier::new(settings.notify);
    let mut running = Due::default();
    let mut shown = Shown::default();
    let mut system = None;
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
        let observation = observe(&mac.checkout);
        if system.is_some() && system != observation.system {
            reload_map(&app, &mac);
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
    /// The menu as last built, so an open menu is rebuilt only when it changes.
    entries: Vec<Entry>,
}

fn show(
    signals: &Signals,
    shown: &mut Shown,
    notifier: &mut Notifier,
    status: &StatusItem,
    settings: &Settings,
) {
    let light = signals.light();
    let summary = signals.summary();
    if shown.summary != summary {
        eprintln!("macbar: {summary}");
        status.set_tooltip(summary.clone());
    }
    if shown.light != Some(light) {
        status.set_icon(light);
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
        light: Some(light),
        summary,
        entries,
    };
}

fn post(id: &str, title: &str, body: &str) {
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

/// Runs the configured editor CLI with these arguments and returns once it
/// started. A non-zero exit is reported to the window when it happens, so the
/// UI never waits on it.
fn open_in_editor(
    editor: &Editor,
    args: &[OsString],
    app: Option<AppHandle<Window>>,
) -> io::Result<()> {
    let mut child = mac::spawn(
        Command::new(editor.command.as_path())
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null()),
    )?;
    let args = args.to_vec();
    let label = editor.label_command();
    thread::spawn(move || {
        let error = match child.wait() {
            Ok(status) if status.success() => return,
            Ok(status) => format!("{label} failed: {status}"),
            Err(err) => format!("{label} failed: {err}"),
        };
        eprintln!("macbar: {error}");
        if let Some(app) = app {
            app.update_if(move |window, _| window.open_failed(&args, error));
        }
    });
    Ok(())
}

/// Opens a URL, About link or log file with `/usr/bin/open`.
fn open_background(target: OsString) {
    thread::spawn(move || {
        if let Err(error) = open_with_system(&target) {
            eprintln!(
                "macbar: /usr/bin/open {} failed: {error}",
                target.to_string_lossy()
            );
        }
    });
}

/// Opens an About link or log file with `/usr/bin/open`.
fn open_external(target: &OsStr) {
    open_background(target.to_os_string());
}

fn open_with_system(target: &OsStr) -> io::Result<()> {
    let mut command = Command::new("/usr/bin/open");
    command.arg(target);
    wait_success(mac::spawn(&mut command)?)
}

fn wait_success(mut child: Child) -> io::Result<()> {
    let status = child.wait()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(status.to_string()))
    }
}

/// Starts an action as declared: an `open` target goes to `/usr/bin/open`;
/// a `run` argv is spawned directly, no shell, and outlives macbar. A failure
/// still names the `mac` command to run by hand.
fn start_terminal(command: String, launch: Launch, notify: Notify) {
    thread::spawn(move || {
        let result = match &launch {
            Launch::Open(target) => open_with_system(OsStr::new(target.as_str())),
            Launch::Run(argv) => run_directly(&argv.program, &argv.args),
        };
        if let Err(error) = result {
            eprintln!("macbar: {command} could not start: {error}");
            if notify.is_quiet(clock::local_time(SystemTime::now())) {
                return;
            }
            post(
                "macbar-open",
                "Could not start the command",
                &format!("Run `{command}` in a terminal."),
            );
        }
    });
}

fn run_directly(program: &Path, args: &[String]) -> io::Result<()> {
    let mut command = Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null());
    wait_success(mac::spawn(&mut command)?)
}
