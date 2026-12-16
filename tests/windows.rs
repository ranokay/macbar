use std::path::PathBuf;

use macbar::report::Status;
use macbar::store::SettingsStore;
use macbar::window::{self, Window};
use rune::{Env, Key, KeyEvent, Mods, QuitReason, QuitResponse, Runtime};

fn window() -> Window {
    let mut state = Window::new(
        PathBuf::from("/Users/me/dotfiles"),
        SettingsStore::defaults(),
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
fn command_f_focuses_the_search() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    let mut handled = false;
    rt.update(|state, tx| handled = window::on_key(state, &command('f'), tx));
    assert!(handled);
    assert!(rt.state.query.focused);
}

#[test]
fn command_q_keeps_macbar_and_the_end_of_the_session_quits_it() {
    let mut rt = Runtime::new(window(), window::view, window::SIZE, Env::new(false, 1.0));
    rt.frame(0.0);
    for (reason, expected) in [
        (QuitReason::User, QuitResponse::Defer),
        (QuitReason::SessionEnd, QuitResponse::Quit),
    ] {
        let mut response = None;
        rt.update(|state, tx| response = Some(window::quit_request(state, reason, tx)));
        assert_eq!(response, Some(expected));
    }
}
