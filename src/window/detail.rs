//! The Map's detail pane: everything about the selected item, its doctor
//! finding, where it is declared and the button that opens that file.

use rune::{Align, El, ScrollSpec, col, text};
use rune_kit::{Button, ButtonVariant, Kit};

use super::Window;
use crate::map::{Item, Section};
use crate::place;
use crate::report::Verdict;
use crate::settings::EditorKind;

pub(super) fn detail(window: &Window, k: &Kit) -> El {
    let c = &k.c;
    let pane = col()
        .key("detail")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(14.0);
    // Like an empty inspector in a Mac app: centred, quieter than content.
    let Some(item) = window.selected_item() else {
        return col()
            .key("detail")
            .w_full()
            .h_full()
            .center()
            .padding(24.0)
            .gap(4.0)
            .child(
                text("No Selection")
                    .key("no-selection")
                    .font(k.ty.ui_medium)
                    .color(c.text_muted),
            )
            .child(
                text("Pick an item to see where it is declared and why.")
                    .font(k.ty.small)
                    .color(c.text_faint)
                    .align(Align::Center)
                    .wrap(),
            );
    };
    let field = |label: &str, value: &str| {
        col()
            .gap(2.0)
            .child(text(label.to_owned()).font(k.ty.small).color(c.text_faint))
            .child(
                text(value.to_owned())
                    .font(k.ty.ui)
                    .color(c.text_base)
                    .wrap()
                    .selectable(true),
            )
    };
    let mut pane = pane.child(
        col()
            .gap(4.0)
            .child(
                text(item.title.clone())
                    .font(k.ty.body_medium)
                    .color(c.text_base)
                    .wrap(),
            )
            .child(
                text(format!("{} › {}", item.section.title(), item.group))
                    .font(k.ty.small)
                    .color(c.text_muted),
            ),
    );
    if let Some(finding) = &item.finding {
        let state = match finding.status {
            Verdict::Fail => &c.danger,
            Verdict::Unknown => &c.info,
            Verdict::Ok | Verdict::Warn => &c.warning,
        };
        pane = pane.child(
            col()
                .key("finding")
                .gap(4.0)
                .padding(10.0)
                .radius(8.0)
                .fill(state.bg)
                .border(1.0, state.border)
                .child(
                    text(format!("mac doctor · {}", finding.id))
                        .font(k.ty.small_medium)
                        .color(state.fg),
                )
                .child(
                    text(finding.detail.clone())
                        .font(k.ty.small)
                        .color(state.fg)
                        .wrap(),
                ),
        );
    }
    if let Some(value) = &item.value {
        pane = pane.child(field(value_label(item), value));
    }
    if let Some(source) = &item.source {
        pane = pane.child(field("Source", source));
    }
    if let Some(why) = &item.why {
        pane = pane.child(field("Why", why));
    }
    // A doctor row's detail is already its finding.
    let repeated = item
        .finding
        .as_ref()
        .is_some_and(|finding| item.description.as_ref() == Some(&finding.detail));
    if let Some(description) = item.description.as_ref().filter(|_| !repeated) {
        pane = pane.child(field("Description", description));
    }
    for (label, fact) in &item.facts {
        pane = pane.child(field(label, fact));
    }
    if let Some(place) = item.place() {
        pane = pane.child(field("Declared in", &place));
    }
    if item.section != Section::Status {
        let editor = &window.settings.editor;
        let at_line = place::editor_args(&window.checkout, &item.origin, editor)
            .is_some_and(|open| open.at_line);
        let label = match (editor.kind, at_line) {
            (EditorKind::Vscode, true) => "Open in VS Code",
            (EditorKind::Vscode, false) => "Open file in VS Code",
            (EditorKind::Zed, true) => "Open in Zed",
            (EditorKind::Zed, false) => "Open file in Zed",
        };
        pane = pane.child(
            Button::new(label)
                .variant(ButtonVariant::Outline)
                .disabled(item.origin.file.is_none())
                .on_press(Window::open_selected)
                .build(k)
                .key("open"),
        );
        if let Some(error) = &window.open_error {
            pane = pane.child(
                text(error.clone())
                    .font(k.ty.small)
                    .color(c.danger.fg)
                    .wrap()
                    .key("open-error"),
            );
        }
    }
    pane
}

fn value_label(item: &Item) -> &'static str {
    match item.section {
        Section::Status if item.key.starts_with("doctor") => "Verdict",
        Section::Status => "Value",
        Section::Apps | Section::Agents => "Version",
        Section::Settings => "Value",
        Section::Services => "Scope",
    }
}
