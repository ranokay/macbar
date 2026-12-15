//! Shared colours and small controls for the Settings and About windows,
//! matching the app's light and dark appearance and the prototype's palette.

use rune::{Align, Color, El, Icon, el, icon, row, text};
use rune_kit::{Kit, glyphs};

pub static GEAR: Icon = Icon {
    name: "macbar-gear",
    view: 16.0,
    body: r#"<circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.6" fill="none"/><path d="M8 1.8v1.6M8 12.6v1.6M14.2 8h-1.6M3.4 8H1.8M12.4 3.6l-1.1 1.1M4.7 11.3l-1.1 1.1M12.4 12.4l-1.1-1.1M4.7 4.7 3.6 3.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" fill="none"/>"#,
};

pub static BELL: Icon = Icon {
    name: "macbar-bell",
    view: 16.0,
    body: r#"<path d="M4 11V7a4 4 0 0 1 8 0v4l1.3 1.5H2.7zM6.6 14a1.5 1.5 0 0 0 2.8 0" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub static TERMINAL: Icon = Icon {
    name: "macbar-terminal",
    view: 16.0,
    body: r#"<rect x="1.8" y="2.8" width="12.4" height="10.4" rx="2" stroke="currentColor" stroke-width="1.6" fill="none"/><path d="m4.6 6.4 2 1.6-2 1.6M8.4 10h3" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

pub fn panel(k: &Kit) -> Color {
    if k.dark {
        Color::srgb_u8(40, 40, 44)
    } else {
        Color::srgb_u8(244, 244, 246)
    }
}

pub fn ink(k: &Kit) -> Color {
    if k.dark {
        Color::srgb_u8(245, 245, 247)
    } else {
        Color::srgb_u8(29, 29, 31)
    }
}

pub fn ink2(k: &Kit) -> Color {
    ink(k).alpha(0.62)
}

pub fn ink3(k: &Kit) -> Color {
    ink(k).alpha(if k.dark { 0.40 } else { 0.42 })
}

pub fn line(k: &Kit) -> Color {
    if k.dark {
        Color::srgba_u8(255, 255, 255, 26)
    } else {
        Color::srgba_u8(0, 0, 0, 23)
    }
}

pub fn fill(k: &Kit) -> Color {
    if k.dark {
        Color::srgba_u8(255, 255, 255, 15)
    } else {
        Color::srgba_u8(0, 0, 0, 12)
    }
}

pub fn fill2(k: &Kit) -> Color {
    if k.dark {
        Color::srgba_u8(255, 255, 255, 26)
    } else {
        Color::srgba_u8(0, 0, 0, 19)
    }
}

pub fn accent() -> Color {
    Color::srgb_u8(10, 132, 255)
}

pub fn ok(k: &Kit) -> Color {
    if k.dark {
        Color::srgb_u8(60, 207, 107)
    } else {
        Color::srgb_u8(48, 161, 78)
    }
}

pub fn form_row(label: &str, control: El, k: &Kit) -> El {
    row()
        .w_full()
        .gap(14.0)
        .items_center()
        .child(
            text(label.to_owned())
                .w(170.0)
                .font(k.ty.ui)
                .color(ink2(k))
                .align(Align::End)
                .truncate(),
        )
        .child(control)
}

/// A read-only select box: its effective value and the dropdown chevron.
pub fn select(value: String, k: &Kit) -> El {
    row()
        .min_h(24.0)
        .px(8.0)
        .py(3.0)
        .gap(8.0)
        .radius(6.0)
        .border(1.0, line(k))
        .fill(fill(k))
        .items_center()
        .child(text(value).font(k.ty.ui).color(ink(k)).truncate())
        .child(icon(&glyphs::CHEVRON_DOWN, 12.0).color(ink2(k)))
}

/// A read-only value box with no dropdown: a time of day.
pub fn field(value: String, k: &Kit) -> El {
    row()
        .min_h(24.0)
        .px(8.0)
        .py(3.0)
        .radius(6.0)
        .border(1.0, line(k))
        .fill(fill(k))
        .items_center()
        .child(text(value).font(k.ty.ui).color(ink(k)).truncate())
}

pub fn toggle(on: bool, k: &Kit) -> El {
    let knob = el().size(15.0, 15.0).radius(7.5).fill(Color::WHITE);
    let track = row()
        .size(32.0, 19.0)
        .radius(9.5)
        .padding(2.0)
        .items_center()
        .fill(if on { ok(k) } else { fill2(k) })
        .child(knob);
    if on {
        track.justify_end()
    } else {
        track.justify_start()
    }
}

pub fn button(label: &str, enabled: bool, k: &Kit) -> El {
    let label_el =
        text(label.to_owned())
            .font(k.ty.ui)
            .color(if enabled { ink(k) } else { ink3(k) });
    let base = row()
        .min_h(24.0)
        .px(12.0)
        .py(4.0)
        .radius(6.0)
        .border(1.0, line(k))
        .fill(fill(k))
        .items_center()
        .child(label_el);
    if enabled {
        base.hover_fill(fill2(k))
    } else {
        base.disabled(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Cx, Env, Runtime, col};

    #[test]
    fn a_disabled_button_ignores_a_press_handler() {
        fn view(_state: &bool, _: &mut Cx<bool>) -> El {
            let k = Kit::neutral(false);
            col().size(120.0, 60.0).child(
                button("Log", false, &k)
                    .key("button")
                    .on_press(|state: &mut bool| *state = true),
            )
        }
        let mut rt = Runtime::new(false, view, (120.0, 60.0), Env::new(false, 1.0));
        rt.frame(0.0);
        let (x, y) = rt.find("button").expect("button");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(0.1);
        assert!(!rt.state, "a disabled button must not fire on_press");
    }
}
