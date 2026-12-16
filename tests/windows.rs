use std::path::PathBuf;

use macbar::report::Status;
use macbar::store::SettingsStore;
use macbar::window::{self, Window};
use rune::{Env, Key, KeyEvent, Mods, QuitReason, Runtime, Shell};

fn window() -> Window {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        SettingsStore::defaults(PathBuf::from("/Users/me/dotfiles")),
        |_, _, _, _| Ok(()),
    );
    let status: Status =
        serde_json::from_str(include_str!("fixtures/map/status.json")).expect("status fixture");
    state.set_signals(Some(Ok(status)), None);
    state
}

fn command(key: char) -> KeyEvent {
    KeyEvent {
        key: Key::Command(key),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    }
}

#[test]
fn command_w_closes_the_map() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let mut handled = false;
    rt.update(|state, tx| handled = window::on_key(state, &command('w'), tx));
    assert!(handled);
    assert_eq!(rt.take_shell_request(), Some(Shell::Close));
}

#[test]
fn command_f_focuses_the_search() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let mut handled = false;
    rt.update(|state, tx| handled = window::on_key(state, &command('f'), tx));
    assert!(handled);
    assert!(rt.state.query.focused);
}

#[test]
fn command_q_closes_the_map_and_the_settings_window_without_quitting() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let mut response = None;
    rt.update(|state, tx| {
        response = Some(window::quit_request(state, QuitReason::User, tx));
    });
    assert_eq!(response, Some(rune::QuitResponse::Defer));
    assert_eq!(rt.take_shell_request(), Some(Shell::Close));

    rt.update(|state, tx| {
        response = Some(window::quit_request(state, QuitReason::SessionEnd, tx));
    });
    assert_eq!(response, Some(rune::QuitResponse::Quit));
}

#[test]
fn closing_the_map_releases_the_dock_when_no_dock_is_set() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    rt.update(window::closed);
    assert!(rt.state.dock.is_none());
}
