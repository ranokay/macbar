//! The read-only Settings window: General, Notifications and Actions tabs,
//! showing the effective values declared in the dotfiles. The only action is
//! "Edit…", which opens the declaring file in the configured editor.

use std::fmt;

use rune::{Cx, El, TextStyle, col, el, icon, row, text};
use rune_kit::Kit;

use super::style::{self, accent, fill, fill2, ink, ink2, ink3, line};

use super::{SettingsTab, Window};
use crate::about;
use crate::menu::{self, ActionName};
use crate::settings::{
    ClickOpens, Editor, EditorKind, GithubMinutes, IconStyle, Launch, MacMinutes, NonEmpty,
    RelativePath, TimeOfDay,
};

const CONTROL_WIDTH: f32 = 332.0;
const HINT: TextStyle = TextStyle::new(12.0, 400.0).lh(16.0);
const DETAIL: TextStyle = TextStyle::new(11.5, 400.0).lh(15.0);
const TAB_LABEL: TextStyle = TextStyle::new(11.5, 500.0).lh(15.0);

pub(super) fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let k = Kit::neutral(cx.system_dark());
    col()
        .key("settings")
        .w_full()
        .h_full()
        .fill(style::panel(&k))
        .child(bar(window, &k))
        .child(el().w_full().h(1.0).fill(line(&k)))
        .child(body(window, &k))
}

fn bar(window: &Window, k: &Kit) -> El {
    let mut tabs = row().key("tabs").gap(2.0).items_center();
    for tab in SettingsTab::ALL {
        let selected = window.settings_tab == tab;
        let color = if selected { accent() } else { ink2(k) };
        let glyph = match tab {
            SettingsTab::General => &style::GEAR,
            SettingsTab::Notifications => &style::BELL,
            SettingsTab::Actions => &style::TERMINAL,
        };
        let mut button = col()
            .key(format!("tab:{}", tab.id()))
            .px(12.0)
            .py(5.0)
            .gap(2.0)
            .radius(6.0)
            .items_center()
            .hover_fill(fill(k))
            .on_press(move |window: &mut Window, tx: &mut rune::Tx| window.show_tab(tab, tx))
            .child(icon(glyph, 20.0).color(color))
            .child(text(tab.title().to_owned()).font(TAB_LABEL).color(color));
        if selected {
            button = button.fill(fill2(k));
        }
        tabs = tabs.child(button);
    }
    row()
        .key("bar")
        .w_full()
        .h(52.0)
        .px(14.0)
        .items_center()
        .window_drag()
        .child(el().w(52.0))
        .child(row().grow(1.0).justify_center().items_center().child(tabs))
        .child(el().w(52.0))
}

fn body(window: &Window, k: &Kit) -> El {
    let mut form = col()
        .key(format!("pane:{}", window.settings_tab.id()))
        .w_full()
        .gap(12.0);
    form = match window.settings_tab {
        SettingsTab::General => general(window, form, k),
        SettingsTab::Notifications => notifications(window, form, k),
        SettingsTab::Actions => actions(window, form, k),
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(22.0)
        .pt(18.0)
        .pb(22.0)
        .child(form)
}

fn general(window: &Window, mut form: El, k: &Kit) -> El {
    let settings = &window.settings;
    form = form
        .child(style::form_row(
            "Check this Mac every",
            style::select(settings.checks.mac_minutes.label(), k),
            k,
        ))
        .child(style::form_row(
            "Check GitHub every",
            style::select(settings.checks.github_minutes.label(), k),
            k,
        ))
        .child(
            style::form_row(
                "",
                col().w(CONTROL_WIDTH).child(
                    text("Waking the Mac, a new HEAD or a new generation checks at once.")
                        .font(HINT)
                        .color(ink3(k))
                        .wrap(),
                ),
                k,
            )
            .mt(-6.0),
        )
        .child(style::form_row(
            "Menu bar icon",
            style::select(settings.icon.label().to_owned(), k),
            k,
        ));
    let edit = style::button("Edit…", true, k)
        .key("edit")
        .on_press(|window: &mut Window| window.edit_declared());
    let declared = row()
        .gap(8.0)
        .items_center()
        .child(
            text(settings.declared_in.to_string())
                .font(k.ty.mono)
                .color(ink(k))
                .selectable(true),
        )
        .child(edit);
    form = form.child(style::form_row("Declared in dotfiles", declared, k));
    if let Some(error) = &window.open_error {
        form = form.child(style::form_row(
            "",
            text(error.clone())
                .key("edit-error")
                .font(k.ty.small)
                .color(k.c.danger.fg)
                .wrap(),
            k,
        ));
    }
    form.child(style::form_row(
        "Checkout",
        text(about::checkout_display(&window.checkout))
            .font(k.ty.mono)
            .color(ink(k))
            .selectable(true),
        k,
    ))
}

fn notifications(window: &Window, mut form: El, k: &Kit) -> El {
    let notify = &window.settings.notify;
    let toggles = [
        ("a doctor check fails", notify.doctor_fails),
        ("a doctor check warns", notify.doctor_warns),
        ("an update PR passes its checks", notify.update_passing),
        ("a setting waits for a login", notify.login_waiting),
    ];
    for (index, (label, on)) in toggles.into_iter().enumerate() {
        let control = row()
            .gap(8.0)
            .items_center()
            .child(style::toggle(on, k))
            .child(text(label.to_owned()).font(k.ty.ui).color(ink(k)));
        let heading = if index == 0 { "Notify when" } else { "" };
        form = form.child(style::form_row(heading, control, k));
    }
    form = form.child(style::form_row(
        "Click opens",
        style::select(notify.click_opens.label().to_owned(), k),
        k,
    ));
    let quiet = match notify.quiet_hours {
        Some(quiet) => row()
            .gap(4.0)
            .items_center()
            .child(style::field(quiet.from.to_string(), k))
            .child(text("–").font(k.ty.ui).color(ink2(k)))
            .child(style::field(quiet.to.to_string(), k)),
        None => text("Off").key("quiet-off").font(k.ty.ui).color(ink3(k)),
    };
    let control = row()
        .gap(8.0)
        .items_center()
        .child(style::toggle(notify.quiet_hours.is_some(), k))
        .child(quiet);
    form.child(style::form_row("Quiet hours", control, k))
}

fn actions(window: &Window, mut form: El, k: &Kit) -> El {
    let settings = &window.settings;
    let editor = col()
        .gap(2.0)
        .items_start()
        .child(style::select(settings.editor.kind.label().to_owned(), k))
        .child(
            text(settings.editor.command.as_path().display().to_string())
                .key("editor-command")
                .font(DETAIL)
                .color(ink3(k))
                .wrap(),
        );
    form = form
        .child(style::form_row(
            "Run commands in",
            style::select(settings.terminal.to_string(), k),
            k,
        ))
        .child(style::form_row("Open files in", editor, k));
    for name in ActionName::ALL {
        let launch = settings.actions.get(name);
        let control = col()
            .key(format!("action:{}", name.id()))
            .w(CONTROL_WIDTH)
            .gap(1.0)
            .child(
                text(menu::terminal_command(name))
                    .font(k.ty.mono)
                    .color(ink(k)),
            )
            .child(text(launch.describe()).font(DETAIL).color(ink3(k)).wrap());
        form = form.child(style::form_row(name.label(), control, k));
    }
    form
}

impl MacMinutes {
    pub fn label(self) -> String {
        format!("{} minutes", self as u64)
    }
}

impl GithubMinutes {
    pub fn label(self) -> String {
        match self {
            GithubMinutes::Sixty => "hour".to_owned(),
            other => format!("{} minutes", other as u64),
        }
    }
}

impl ClickOpens {
    pub fn label(self) -> &'static str {
        match self {
            ClickOpens::Map => "the Map, failing rows first",
            ClickOpens::Menu => "the menu",
        }
    }
}

impl IconStyle {
    pub fn label(self) -> &'static str {
        match self {
            IconStyle::Template => "Ring (template)",
            IconStyle::Colour => "Ring, coloured by state",
        }
    }
}

impl EditorKind {
    pub fn label(self) -> &'static str {
        match self {
            EditorKind::Vscode => "VS Code",
            EditorKind::Zed => "Zed",
        }
    }
}

impl Editor {
    /// How an error from the editor names the CLI: "VS Code's code" or "Zed".
    pub fn label_command(&self) -> String {
        match self.kind {
            EditorKind::Vscode => "VS Code's code".to_owned(),
            EditorKind::Zed => "Zed".to_owned(),
        }
    }
}

impl Launch {
    /// How the Settings window describes the launch, after the `mac` command.
    pub fn describe(&self) -> String {
        match self {
            Launch::Open(target) => format!("opens {target}"),
            Launch::Run(argv) => {
                let mut words = vec![quoted(&argv.program.to_string_lossy())];
                words.extend(argv.args.iter().map(|arg| quoted(arg)));
                format!("runs {}", words.join(" "))
            }
        }
    }
}

fn quoted(arg: &str) -> String {
    let plain = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:@%+=,".contains(c));
    if plain {
        arg.to_owned()
    } else {
        format!("{arg:?}")
    }
}

impl fmt::Display for RelativePath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_path().display())
    }
}

impl fmt::Display for NonEmpty {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl fmt::Display for TimeOfDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}", self.minutes() / 60, self.minutes() % 60)
    }
}
