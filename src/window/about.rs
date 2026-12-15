//! The About window: the macbar icon, version, Rune revision, how it reads
//! `mac`, the checkout, the running generation and three links.

use std::ffi::OsStr;
use std::sync::OnceLock;

use rune::{Cx, El, Pixels, TextStyle, col, el, row, text};
use rune_kit::Kit;

use super::style::{self, ink, ink2, ink3};
use super::{ABOUT_SIZE, Window};
use crate::icon;

const ROW_WIDTH: f32 = ABOUT_SIZE.0 - 48.0;
const LABEL_WIDTH: f32 = 72.0;
const VALUE_WIDTH: f32 = ROW_WIDTH - LABEL_WIDTH - 12.0;

fn logo() -> &'static Pixels {
    static LOGO: OnceLock<Pixels> = OnceLock::new();
    LOGO.get_or_init(|| Pixels::from_rgba(144, 144, icon::app_icon(144)))
}

pub(super) fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let k = Kit::neutral(cx.system_dark());
    let mut detail = col().key("about-detail").gap(4.0).items_center();
    let mono = TextStyle::new(11.5, 400.0).mono().lh(16.0);
    let body = TextStyle::new(12.5, 400.0).lh(18.0);
    let rows = [
        ("Rune", crate::about::rune_rev().to_owned()),
        ("Reads", "mac … --json".to_owned()),
        ("Checkout", crate::about::checkout_display(&window.checkout)),
    ];
    for (label, value) in rows {
        detail = detail.child(about_row(label, value, mono, &k));
    }
    detail = detail.child(about_row(
        "Generation",
        crate::about::generation_text(window.status.as_ref()),
        body,
        &k,
    ));
    let release = crate::about::release_url();
    let release_button = style::button("Release notes", true, &k)
        .key("link:release-notes")
        .on_press(move |window: &mut Window| {
            (window.open_external)(OsStr::new(&release));
        });
    let adr_button = style::button("ADR 0020", true, &k)
        .key("link:adr")
        .on_press(|window: &mut Window| {
            (window.open_external)(OsStr::new(crate::about::ADR_URL));
        });
    let log_button = if window.log.is_some() {
        style::button("Log", true, &k)
            .key("link:log")
            .on_press(|window: &mut Window| {
                let open = window.open_external;
                if let Some(log) = window.log.as_deref() {
                    open(log.as_os_str());
                }
            })
    } else {
        style::button("Log", false, &k).key("link:log")
    };
    col()
        .key("about")
        .w_full()
        .h_full()
        .fill(style::panel(&k))
        .child(row().key("bar").w_full().h(52.0).window_drag())
        .child(
            col()
                .key("about-body")
                .w_full()
                .grow(1.0)
                .px(24.0)
                .pt(8.0)
                .pb(24.0)
                .items_center()
                .child(el().size(72.0, 72.0).radius(18.0).pixels(logo()))
                .child(
                    text("macbar")
                        .font(TextStyle::new(18.0, 650.0).lh(24.0))
                        .color(ink(&k))
                        .mt(10.0),
                )
                .child(
                    text(crate::about::version_line())
                        .font(k.ty.ui)
                        .color(ink2(&k))
                        .mt(2.0)
                        .mb(14.0),
                )
                .child(detail.mb(16.0))
                .child(
                    row()
                        .key("about-links")
                        .gap(8.0)
                        .items_center()
                        .child(release_button)
                        .child(adr_button)
                        .child(log_button),
                ),
        )
}

fn about_row(label: &str, value: String, font: TextStyle, k: &Kit) -> El {
    row()
        .w(ROW_WIDTH)
        .gap(12.0)
        .items_center()
        .child(
            text(label.to_owned())
                .w(LABEL_WIDTH)
                .align(rune::Align::End)
                .font(k.ty.ui)
                .color(ink3(k)),
        )
        .child(
            text(value)
                .font(font)
                .color(ink(k))
                .selectable(true)
                .max_w(VALUE_WIDTH)
                .truncate(),
        )
}
