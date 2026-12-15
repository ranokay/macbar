use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use macbar::report::Status;
use macbar::settings::{Editor, EditorCommand, EditorKind, RelativePath, Settings};
use macbar::window::{self, Page, SettingsTab, Window};
use rune::{Env, Key, KeyEvent, Mods, Runtime, Shell};

static EDIT_CALL: Mutex<Option<(Editor, Vec<OsString>)>> = Mutex::new(None);
static OPENED: Mutex<Vec<OsString>> = Mutex::new(Vec::new());
static QUIET_OPENED: Mutex<Vec<OsString>> = Mutex::new(Vec::new());
static MISSING_EDIT_CALLED: AtomicBool = AtomicBool::new(false);

fn settings() -> Settings {
    Settings::parse(include_str!("fixtures/settings.json")).expect("settings fixture")
}

fn status() -> Status {
    serde_json::from_str(include_str!("fixtures/map/status.json")).expect("status fixture")
}

fn record_edit(
    editor: &Editor,
    args: &[OsString],
    _: Option<rune::AppHandle<Window>>,
) -> io::Result<()> {
    *EDIT_CALL.lock().expect("edit call lock") = Some((editor.clone(), args.to_vec()));
    Ok(())
}

fn record_missing_edit(
    _: &Editor,
    _: &[OsString],
    _: Option<rune::AppHandle<Window>>,
) -> io::Result<()> {
    MISSING_EDIT_CALLED.store(true, Ordering::SeqCst);
    Ok(())
}

fn record_external(target: &OsStr) {
    OPENED
        .lock()
        .expect("opened lock")
        .push(target.to_os_string());
}

fn record_external_quiet(target: &OsStr) {
    QUIET_OPENED
        .lock()
        .expect("opened lock")
        .push(target.to_os_string());
}

fn press(rt: &mut Runtime<Window>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("no {key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(0.1);
}

fn has_text(rt: &Runtime<Window>, needle: &str) -> bool {
    rt.elements()
        .into_iter()
        .filter_map(|info| info.text)
        .any(|text| text.contains(needle))
}

fn checkout_with_declared(name: &str, declared: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let path = root.join(declared);
    fs::create_dir_all(path.parent().expect("parent")).expect("scratch dirs");
    fs::write(&path, "{}").expect("declaring file");
    root
}

fn settings_window(settings: Settings) -> Window {
    let mut state = Window::new(PathBuf::from("/Users/me/dotfiles"), settings, record_edit);
    state.page = Page::Settings;
    state.set_signals(Some(Ok(status())), None);
    state
}

#[test]
fn settings_shows_every_tab_read_only() {
    let mut rt = Runtime::new(
        settings_window(settings()),
        window::view,
        Page::Settings.size(SettingsTab::General),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for key in [
        "tab:general",
        "tab:notifications",
        "tab:actions",
        "edit",
        "pane:general",
    ] {
        assert!(rt.find(key).is_some(), "{key}");
    }
    for expected in [
        "Check this Mac every",
        "15 minutes",
        "Check GitHub every",
        "30 minutes",
        "Waking the Mac, a new HEAD or a new generation checks at once.",
        "Menu bar icon",
        "Ring (template)",
        "Declared in dotfiles",
        "modules/home/macbar.nix",
        "Edit…",
        "Checkout",
        "dotfiles",
    ] {
        assert!(has_text(&rt, expected), "missing {expected}");
    }
    assert!(
        !has_text(&rt, "Open at login"),
        "launchd owns Open at login; it is left out"
    );

    press(&mut rt, "tab:notifications");
    assert_eq!(rt.state.settings_tab, SettingsTab::Notifications);
    for expected in [
        "Notify when",
        "a doctor check fails",
        "a doctor check warns",
        "an update PR passes its checks",
        "a setting waits for a login",
        "Click opens",
        "the Map, failing rows first",
        "Quiet hours",
        "22:00",
        "08:00",
    ] {
        assert!(has_text(&rt, expected), "missing {expected}");
    }
    assert!(rt.find("pane:notifications").is_some());
    assert!(rt.find("pane:general").is_none());

    press(&mut rt, "tab:actions");
    assert_eq!(rt.state.settings_tab, SettingsTab::Actions);
    for expected in [
        "Run commands in",
        "Warp",
        "Open files in",
        "VS Code",
        "Apply runs",
        "Pull and apply runs",
        "Show diff runs",
        "Doctor runs",
        "mac apply",
        "mac apply --pull",
        "mac diff",
        "mac doctor",
        "opens warp://tab_config/mac_apply?new_window=true",
        "runs /Applications/Rex.app/Contents/MacOS/rex run -- mac doctor",
        "/etc/profiles/per-user/ranokay/bin/code",
    ] {
        assert!(has_text(&rt, expected), "missing {expected}");
    }
    assert!(rt.find("pane:actions").is_some());
}

#[test]
fn notifications_show_quiet_hours_off_or_their_times() {
    let mut quiet_off = settings();
    quiet_off.notify.quiet_hours = None;
    quiet_off.notify.click_opens = macbar::settings::ClickOpens::Menu;
    let mut state = settings_window(quiet_off);
    state.settings_tab = SettingsTab::Notifications;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::Settings.size(SettingsTab::Notifications),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    assert!(has_text(&rt, "Quiet hours"));
    assert!(has_text(&rt, "Off"));
    assert!(!has_text(&rt, "22:00"));
    assert!(has_text(&rt, "the menu"));
}

#[test]
fn edit_opens_the_declaring_file_in_the_configured_editor() {
    let mut custom = settings();
    custom.declared_in =
        RelativePath::try_from(PathBuf::from("hosts/mac.nix")).expect("relative path");
    custom.editor = Editor {
        kind: EditorKind::Zed,
        command: EditorCommand::try_from(PathBuf::from("/opt/homebrew/bin/zed"))
            .expect("absolute path"),
    };
    let scratch = checkout_with_declared("windows-edit", "hosts/mac.nix");
    let mut state = Window::new(scratch.clone(), custom.clone(), record_edit);
    state.page = Page::Settings;
    *EDIT_CALL.lock().expect("edit call lock") = None;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::Settings.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    press(&mut rt, "edit");
    let expected = scratch.join("hosts/mac.nix").into_os_string();
    assert_eq!(
        rt.state.last_edit,
        Some(vec![expected.clone()]),
        "Zed opens the path with no --goto"
    );
    assert_eq!(rt.state.edit_error, None);
    assert_eq!(rt.state.open_error, None);
    let call = EDIT_CALL.lock().expect("edit call lock").clone();
    assert_eq!(call, Some((custom.editor.clone(), vec![expected])));
}

#[test]
fn a_missing_editor_shows_its_error_under_edit() {
    let scratch = checkout_with_declared("windows-missing-editor", "modules/home/macbar.nix");
    let mut state = Window::new(scratch, settings(), |_, _, _| {
        Err(io::Error::from(io::ErrorKind::NotFound))
    });
    state.page = Page::Settings;
    state.open_error = Some("Map error".to_owned());
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::Settings.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.find("edit-error").is_none());
    press(&mut rt, "edit");
    assert!(
        rt.state
            .edit_error
            .as_deref()
            .is_some_and(|error| error.starts_with("VS Code's code did not start")),
        "{:?}",
        rt.state.edit_error
    );
    assert_eq!(rt.state.open_error.as_deref(), Some("Map error"));
    assert!(has_text(&rt, "VS Code's code did not start"));
    assert!(has_text(&rt, "Declared in dotfiles"));
    press(&mut rt, "tab:actions");
    assert_eq!(rt.state.edit_error, None, "changing tabs clears the error");
    assert_eq!(
        rt.state.open_error.as_deref(),
        Some("Map error"),
        "the Map's error stays separate"
    );
}

#[test]
fn edit_reports_a_missing_declaring_file() {
    MISSING_EDIT_CALLED.store(false, Ordering::SeqCst);
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        settings(),
        record_missing_edit,
    );
    state.page = Page::Settings;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::Settings.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    assert!(rt.find("edit-error").is_none());
    press(&mut rt, "edit");
    let missing = "/Users/me/dotfiles/modules/home/macbar.nix does not exist";
    assert_eq!(rt.state.edit_error.as_deref(), Some(missing));
    assert!(rt.state.last_edit.is_none());
    assert!(!MISSING_EDIT_CALLED.load(Ordering::SeqCst));
    assert!(has_text(&rt, missing));
    assert!(rt.find("edit-error").is_some());
}

#[test]
fn about_shows_the_facts_and_links_open_their_targets() {
    let mut state = Window::new(PathBuf::from("/Users/me/dotfiles"), settings(), record_edit);
    state.page = Page::About;
    state.log = Some(PathBuf::from("/tmp/macbar.log"));
    state.set_signals(Some(Ok(status())), None);
    state.open_external = record_external;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::About.size(SettingsTab::General),
        Env::new(true, 1.0),
    );
    rt.frame(0.0);
    for expected in [
        "macbar".to_owned(),
        macbar::about::version_line(),
        macbar::about::rune_rev().to_owned(),
        "mac … --json".to_owned(),
        "21 · bd31a0a".to_owned(),
        "Release notes".to_owned(),
        "ADR 0020".to_owned(),
        "Log".to_owned(),
    ] {
        assert!(has_text(&rt, &expected), "missing {expected}");
    }
    assert!(has_text(&rt, "dotfiles"));

    OPENED.lock().expect("opened lock").clear();
    press(&mut rt, "link:release-notes");
    press(&mut rt, "link:adr");
    press(&mut rt, "link:log");
    let opened = OPENED.lock().expect("opened lock").clone();
    assert_eq!(
        opened,
        vec![
            OsString::from(macbar::about::release_url()),
            OsString::from(macbar::about::ADR_URL),
            OsString::from("/tmp/macbar.log"),
        ]
    );
}

#[test]
fn about_without_a_log_file_ignores_the_log_link() {
    let mut state = Window::new(PathBuf::from("/Users/me/dotfiles"), settings(), record_edit);
    state.page = Page::About;
    state.open_external = record_external_quiet;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::About.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    QUIET_OPENED.lock().expect("opened lock").clear();
    press(&mut rt, "link:log");
    assert!(QUIET_OPENED.lock().expect("opened lock").is_empty());
    assert!(has_text(&rt, "not read yet"), "no status reading yet");
}

#[test]
fn long_declared_path_keeps_edit_visible() {
    let mut long = settings();
    long.declared_in = RelativePath::try_from(PathBuf::from(format!(
        "modules/home/{}/macbar.nix",
        "very-long-directory/".repeat(8)
    )))
    .expect("relative path");
    let mut state = settings_window(long);
    state.page = Page::Settings;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::Settings.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    let edit = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("edit"))
        .expect("edit button");
    assert!(
        edit.rect[0] + edit.rect[2] <= Page::Settings.size(SettingsTab::General).0,
        "{:?}",
        edit.rect
    );
}

#[test]
fn long_about_checkout_stays_within_the_window() {
    let checkout = PathBuf::from(format!(
        "/opt/{}/dotfiles",
        "very-long-directory/".repeat(8)
    ));
    let mut state = Window::new(checkout.clone(), settings(), record_edit);
    state.page = Page::About;
    let mut rt = Runtime::new(
        state,
        window::view,
        Page::About.size(SettingsTab::General),
        Env::new(false, 1.0),
    );
    rt.frame(0.0);
    let value = rt
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some(checkout.to_str().expect("utf8")))
        .expect("checkout value");
    assert!(
        value.rect[0] + value.rect[2] <= window::ABOUT_SIZE.0,
        "{:?}",
        value.rect
    );
}

#[test]
fn pages_carry_the_sizes_the_window_uses() {
    let general = SettingsTab::General;
    assert_eq!(Page::Map.size(general), window::SIZE);
    assert_eq!(Page::Map.min_size(general), window::MIN_SIZE);
    assert_eq!(Page::Map.max_size(general), None);
    for tab in SettingsTab::ALL {
        assert_eq!(Page::Settings.size(tab), tab.size());
        assert_eq!(Page::Settings.min_size(tab), tab.size());
        assert_eq!(Page::Settings.max_size(tab), Some(tab.size()));
    }
    assert!(SettingsTab::General.size() != SettingsTab::Actions.size());
    assert_eq!(Page::About.size(general), window::ABOUT_SIZE);
    assert_eq!(Page::About.max_size(general), Some(window::ABOUT_SIZE));
}

#[test]
fn command_w_closes_the_window_from_every_page() {
    let event = KeyEvent {
        key: Key::Command('w'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    };
    for page in [Page::Map, Page::Settings, Page::About] {
        let mut state = settings_window(settings());
        state.page = page;
        let mut rt = Runtime::new(
            state,
            window::view,
            Page::Map.size(SettingsTab::General),
            Env::new(false, 1.0),
        );
        rt.frame(0.0);
        let mut handled = false;
        rt.update(|state, tx| handled = window::on_key(state, &event, tx));
        assert!(handled, "{page:?}");
        assert_eq!(rt.take_shell_request(), Some(Shell::Close), "{page:?}");
    }
}
