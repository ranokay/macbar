use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use macbar::about;
use macbar::about_panel;
use macbar::dock::Dock;
use macbar::launch;
use macbar::mac::Mac;
use macbar::menu::Action;
use macbar::refresh::{self, Message, SharedSignals};
use macbar::settings::{ClickOpens, Declared, Settings};
use macbar::settings_control;
use macbar::settings_window;
use macbar::status_item::StatusItem;
use macbar::store::SettingsStore;
use macbar::window::{self, Window};
use rune::{App, AppSpec, Chrome, PrewarmEffects};

const COMMAND_TIMEOUT: Duration = Duration::from_secs(300);
const USAGE: &str = "usage: macbar --mac <path to mac> --checkout <dotfiles checkout> [--settings <declared settings.json>] [--log <stderr log>]
       macbar --check-settings <declared settings.json> --checkout <dotfiles checkout>
see docs/settings.md";

enum Invocation {
    Version,
    CheckSettings {
        declared: PathBuf,
        checkout: PathBuf,
    },
    Run {
        mac: Mac,
        log: Option<PathBuf>,
        declared: Box<Declared>,
    },
}

fn main() -> ExitCode {
    let command = match parse(std::env::args().skip(1)) {
        Ok(command) => command,
        Err(message) => {
            eprintln!("macbar: {message}\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let (mac, log, declared) = match command {
        Invocation::Version => {
            println!("macbar {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Invocation::CheckSettings { declared, checkout } => {
            return match Settings::load(&declared, &checkout) {
                Ok(_) => {
                    println!("ok");
                    ExitCode::SUCCESS
                }
                Err(message) => {
                    eprintln!("{message}");
                    ExitCode::from(2)
                }
            };
        }
        Invocation::Run { mac, log, declared } => (mac, log, *declared),
    };
    if let Some(log) = &log {
        rotate(log);
    }
    let store = match SettingsStore::new(mac.checkout.clone(), declared) {
        Ok(store) => store,
        Err(message) => {
            eprintln!("macbar: {message}");
            return ExitCode::from(2);
        }
    };
    let app = App::new(AppSpec {
        min_size: Some(window::MIN_SIZE),
        on_key: Some(window::on_key),
        ..AppSpec::new("Macbar", window::SIZE, blank, window::view)
    });
    let handle = app.handle();
    let dock = Dock::new(handle.clone());
    let checkout = mac.checkout.clone();
    let init_handle = handle.clone();
    let init_store = store.clone();
    let init_dock = dock.clone();
    let app = app
        .init(move || {
            let mut state =
                Window::new(checkout.clone(), init_store.clone(), launch::open_in_editor);
            state.app = Some(init_handle.clone());
            state.dock = Some(init_dock.clone());
            state
        })
        .args(Vec::<String>::new())
        .windowless()
        .accessory()
        // WA-008: Rune's implicit default enter/exit fade paints fading content
        // as layers without registering LAYER_EFFECTS_HOOK. Prewarming ISOLATION
        // registers the hook; without it, faded content panics in debug builds.
        .prewarm_effects(PrewarmEffects::ISOLATION)
        // The traffic lights sit centred on the toolbar inside the framed pane.
        .chrome(Chrome {
            full_size_content: true,
            traffic_lights: Some((16.0, 25.0)),
            drag_regions: true,
        })
        .on_close(window::closed)
        .on_quit_request_with_reason(window::quit_request);
    let signals: SharedSignals = Arc::default();
    let (sender, receiver) = mpsc::channel();
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let on_action: Arc<dyn Fn(Action) + Send + Sync> = {
        let signals = Arc::clone(&signals);
        let app = handle.clone();
        let sender = sender.clone();
        let mac = mac.clone();
        let store = store.clone();
        let dock = dock.clone();
        let log = log.clone();
        let home = home.clone();
        Arc::new(move |action: Action| match action {
            Action::Open(url) => launch::open_background(url),
            Action::Terminal {
                command,
                launch: action,
            } => launch::start_terminal(command, action, refresh::post),
            Action::CheckNow => {
                if sender.send(Message::CheckNow).is_err() {
                    eprintln!("macbar: the refresh thread has stopped");
                }
            }
            Action::OpenMap => refresh::open_map(&app, &mac, &signals, &dock),
            Action::OpenSettings => {
                dock.settings_opened();
                let changed = store.reread();
                settings_window::show(settings_control::content(&store, None, home.as_deref()));
                if changed && sender.send(Message::SettingsChanged).is_err() {
                    eprintln!("macbar: the refresh thread has stopped");
                }
            }
            Action::OpenAbout => {
                let generation =
                    about::generation_text(refresh::signals_of(&signals).status.as_ref());
                about_panel::show(generation, log.clone());
            }
            Action::Quit => app.quit(),
        })
    };
    let status = match StatusItem::new(Arc::clone(&signals), store.clone(), on_action) {
        Ok(item) => item,
        Err(err) => {
            eprintln!("macbar: the menu bar item could not be created: {err}");
            return ExitCode::FAILURE;
        }
    };
    settings_control::install(
        &store,
        &dock,
        Arc::new({
            let sender = sender.clone();
            move || {
                if sender.send(Message::SettingsChanged).is_err() {
                    eprintln!("macbar: the refresh thread has stopped");
                }
            }
        }),
    );
    if rune_notify::available() {
        // A click opens the Map or pops the menu open, as the preferences say.
        let app = handle.clone();
        let mac = mac.clone();
        let signals = Arc::clone(&signals);
        let store = store.clone();
        let dock = dock.clone();
        let click_status = status;
        rune_notify::on_click(move |_| {
            let settings = store.current();
            match settings.preferences().notify.click_opens {
                ClickOpens::Map => refresh::open_map(&app, &mac, &signals, &dock),
                ClickOpens::Menu => click_status.open_menu(),
            }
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
        let refresh_store = store.clone();
        thread::spawn(move || {
            refresh::run(mac, refresh_store, signals, status, app, sender, receiver)
        });
    }
    app.run();
    status.remove();
    ExitCode::SUCCESS
}

fn path_arg(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    let value = args.next().ok_or_else(|| format!("{flag} needs a path"))?;
    if value.starts_with("--") {
        return Err(format!("{flag} needs a path, got option {value}"));
    }
    Ok(PathBuf::from(value))
}

fn parse(args: impl Iterator<Item = String>) -> Result<Invocation, String> {
    let args: Vec<String> = args.collect();
    if args.iter().any(|arg| arg == "--version") {
        return Ok(Invocation::Version);
    }
    let mut program = None;
    let mut checkout = None;
    let mut log = None;
    let mut settings_path = None;
    let mut check_settings = None;
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mac" => program = Some(path_arg(&mut args, "--mac")?),
            "--checkout" => checkout = Some(path_arg(&mut args, "--checkout")?),
            "--log" => log = Some(path_arg(&mut args, "--log")?),
            "--settings" => settings_path = Some(path_arg(&mut args, "--settings")?),
            "--check-settings" => check_settings = Some(path_arg(&mut args, "--check-settings")?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    if let Some(declared) = check_settings {
        if program.is_some() || log.is_some() || settings_path.is_some() {
            return Err("--check-settings cannot be combined with other arguments".to_owned());
        }
        let checkout = checkout.ok_or("--check-settings needs --checkout <dotfiles checkout>")?;
        return Ok(Invocation::CheckSettings { declared, checkout });
    }
    let mac = Mac {
        program: program.ok_or("--mac is required")?,
        checkout: checkout.ok_or("--checkout is required")?,
        timeout: COMMAND_TIMEOUT,
    };
    let declared = match settings_path {
        Some(path) => Declared::load(&path)?,
        None => Declared::default(),
    };
    Ok(Invocation::Run {
        mac,
        log,
        declared: Box::new(declared),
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
    Window::new(
        PathBuf::new(),
        SettingsStore::defaults(PathBuf::new()),
        launch::open_in_editor,
    )
}
