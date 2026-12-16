//! What the Settings window draws: a toolbar of panes over groups of rows, as
//! macOS's own settings windows are laid out.

use rune::{
    Color, Cx, El, Icon, Image, PopupMenu, Shadow, TextStyle, Transition, Tx, col, el, icon, row,
    text,
};
use rune_kit::headless::{TabItem, Tabs, trigger_key};
use rune_kit::{
    Button, ButtonVariant, Callout, HourCycle, Kit, KitCx, Link, Select, Switch, TimeField,
};

use super::{ICON, Pane, SettingsWindow};
use crate::settings::{
    ClickOpens, GithubMinutes, IconStyle, MacMinutes, NonEmpty, Notify, Preferences,
};

const MARGIN: f32 = 20.0;
const ROW: f32 = 36.0;
const ROW_INSET: f32 = 12.0;
const NOTE_LINE: f32 = 14.0;
/// The band the traffic lights sit in, with the title centred on them.
const TITLE: f32 = 32.0;

static GENERAL: Icon = Icon {
    name: "macbar-general",
    view: 24.0,
    body: r#"<path d="M10.27 4.80L10.58 2.51L13.42 2.51L13.73 4.80L15.87 5.69L17.71 4.28L19.72 6.29L18.31 8.13L19.20 10.27L21.49 10.58L21.49 13.42L19.20 13.73L18.31 15.87L19.72 17.71L17.71 19.72L15.87 18.31L13.73 19.20L13.42 21.49L10.58 21.49L10.27 19.20L8.13 18.31L6.29 19.72L4.28 17.71L5.69 15.87L4.80 13.73L2.51 13.42L2.51 10.58L4.80 10.27L5.69 8.13L4.28 6.29L6.29 4.28L8.13 5.69Z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" fill="none"/><circle cx="12" cy="12" r="3.1" stroke="currentColor" stroke-width="1.6" fill="none"/>"#,
};

static NOTIFICATIONS: Icon = Icon {
    name: "macbar-notifications",
    view: 24.0,
    body: r#"<path d="M6 16.5V10.2a6 6 0 0 1 12 0v6.3l1.7 2H4.3z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round" fill="none"/><path d="M9.7 21a2.5 2.5 0 0 0 4.6 0M12 4.2V2.6" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" fill="none"/>"#,
};

pub fn view(window: &SettingsWindow, cx: &mut Cx<SettingsWindow>) -> El {
    let k = like_system_settings(&cx.kit(), cx.accent());
    let pane = match window.pane {
        Pane::General => general(window, &k),
        Pane::Notifications => notifications(window, &k),
    };
    col()
        .key("settings")
        .w_full()
        .fill(k.c.page)
        .child(toolbar(window, &k))
        .child(separator(&k).w_full())
        .child(
            col()
                .key(format!("pane-{}", window.pane.title()))
                .w_full()
                .padding(MARGIN)
                .gap(MARGIN)
                // One pane replaces the other at once, as in System Settings.
                .transition(Transition::none())
                .children(notices(window, &k))
                .children(pane),
        )
}

static UP_DOWN: Icon = Icon {
    name: "macbar-up-down",
    view: 24.0,
    body: r#"<path d="M7.5 9.5L12 5l4.5 4.5M7.5 14.5L12 19l4.5-4.5" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" fill="none"/>"#,
};

/// The kit as System Settings looks: the accent colour chosen there, pop-up
/// buttons in the regular weight with arrows both ways, and a switch that is
/// off in the grey for controls that are off, which shows on a white group.
fn like_system_settings(kit: &Kit, accent: Color) -> Kit {
    let mut k = kit.clone();
    k.glyph.chevron_down = &UP_DOWN;
    k.ty.ui_medium = k.ty.ui;
    k.c.layer_04 = k.c.layer_03;
    k.elevation = k.elevation.with_input([Shadow {
        spread: 0.5,
        color: k.c.icon_muted.alpha(0.5),
        ..Shadow::default()
    }]);
    k.c.bg_accent = accent;
    k.c.text_accent = accent;
    k.c.icon_accent = accent;
    k.c.border_focus = accent;
    k.c.border_active = accent;
    k
}

fn toolbar(window: &SettingsWindow, k: &Kit) -> El {
    let tab = |pane: Pane| {
        let selected = window.pane == pane;
        let ink = if selected {
            k.c.text_accent
        } else {
            k.c.text_muted
        };
        let glyph = match pane {
            Pane::General => &GENERAL,
            Pane::Notifications => &NOTIFICATIONS,
        };
        let trigger = col()
            .key(format!("pane:{}", pane.title()))
            .min_w(64.0)
            .px(8.0)
            .py(5.0)
            .gap(2.0)
            .items_center()
            .radius(k.radius.md)
            .hover(k.c.hover)
            .child(icon(glyph, 22.0).color(ink).a11y_hidden())
            .child(
                text(pane.title())
                    .font(k.ty.small_medium)
                    .color(ink)
                    .a11y_hidden(),
            );
        let trigger = if selected {
            trigger.fill(k.c.layer_02)
        } else {
            trigger
        };
        TabItem::new(pane.title(), pane.title()).trigger(trigger)
    };
    let selected = Pane::ALL.iter().position(|pane| *pane == window.pane);
    let tabs = Tabs::new("panes")
        .label("Settings")
        .tabs(Pane::ALL.map(tab))
        .selected_opt(selected)
        .on_select_tx(|window: &mut SettingsWindow, index, _: &str, tx: &mut Tx| {
            window.show_pane(Pane::ALL[index], tx);
        })
        .tablist(row().gap(4.0))
        .build_tablist();
    col()
        .key("toolbar")
        .w_full()
        .items_center()
        .pb(6.0)
        .window_drag()
        .child(
            row().h(TITLE).center_y().child(
                text(window.pane.title())
                    .key("title")
                    .font(semibold(k.ty.ui))
                    .color(k.c.text_base),
            ),
        )
        .child(tabs)
}

fn notices(window: &SettingsWindow, k: &Kit) -> Vec<El> {
    let off = (window.pane == Pane::Notifications && window.notifications_off).then(|| {
        Callout::info()
            .description("macOS shows none of macbar's notifications.")
            .trailing(
                Button::new("Open System Settings")
                    .variant(ButtonVariant::Outline)
                    .on_press(|_: &mut SettingsWindow| {
                        if let Err(err) = rune_notify::open_settings() {
                            eprintln!("macbar: the notification settings did not open: {err}");
                        }
                    })
                    .build(k),
            )
            .build(k)
            .key("notifications-off")
    });
    let problem = window.problem.as_ref().map(|problem| {
        Callout::warning()
            .description(format!("{}: {problem}", window.file()))
            .trailing(
                Button::new("Open File")
                    .variant(ButtonVariant::Outline)
                    .on_press(SettingsWindow::open_preferences)
                    .build(k),
            )
            .role("alert")
            .build(k)
            .key("problem")
    });
    let errors = [
        ("not-saved", &window.not_saved),
        ("not-opened", &window.not_opened),
    ];
    let errors = errors.into_iter().filter_map(|(key, error)| {
        let callout = Callout::danger().description(error.as_deref()?);
        Some(callout.role("alert").build(k).key(key))
    });
    problem.into_iter().chain(errors).chain(off).collect()
}

fn general(window: &SettingsWindow, k: &Kit) -> Vec<El> {
    let preferences = &window.preferences;
    let settings = window.store.current();
    let declared = settings.declared();
    let icon = Picker {
        key: "icon",
        label: "Menu bar icon",
        image: None,
        options: vec![
            (IconStyle::Template, "Monochrome".to_owned()),
            (IconStyle::Colour, "Coloured by state".to_owned()),
        ],
        current: preferences.icon,
        choose: |preferences, icon| preferences.icon = icon,
    };
    let mac = Picker {
        key: "mac",
        label: "This Mac",
        image: None,
        options: [MacMinutes::Five, MacMinutes::Fifteen, MacMinutes::Thirty]
            .map(|minutes| (minutes, every(minutes.into())))
            .into(),
        current: preferences.checks.mac_minutes,
        choose: |preferences, minutes| preferences.checks.mac_minutes = minutes,
    };
    let github = Picker {
        key: "github",
        label: "GitHub",
        image: None,
        options: [
            GithubMinutes::Fifteen,
            GithubMinutes::Thirty,
            GithubMinutes::Sixty,
        ]
        .map(|minutes| (minutes, every(minutes.into())))
        .into(),
        current: preferences.checks.github_minutes,
        choose: |preferences, minutes| preferences.checks.github_minutes = minutes,
    };
    let terminal = Picker {
        key: "terminal",
        label: "Run commands in",
        image: window.icon(&settings.terminal().bundle_id),
        options: names(declared.terminals.keys()),
        current: preferences.terminal.clone(),
        choose: |preferences, name| preferences.terminal = name,
    };
    let editor = Picker {
        key: "editor",
        label: "Open files in",
        image: window.icon(&settings.editor().bundle_id),
        options: names(declared.editors.keys()),
        current: preferences.editor.clone(),
        choose: |preferences, name| preferences.editor = name,
    };
    vec![
        section("appearance", None, [icon.row(window, k)], None, k),
        section(
            "checks",
            Some("Check for changes"),
            [mac.row(window, k), github.row(window, k)],
            Some(footnote(
                "macbar also checks when the Mac wakes, after a commit and after mac apply.",
                k,
            )),
            k,
        ),
        section(
            "apps",
            None,
            [terminal.row(window, k), editor.row(window, k)],
            Some(saved_in(window, k)),
            k,
        ),
    ]
}

fn notifications(window: &SettingsWindow, k: &Kit) -> Vec<El> {
    let notify = &window.preferences.notify;
    let rules = [
        toggle_row(
            window,
            "doctor-fails",
            "A doctor check fails",
            notify.doctor_fails,
            |notify, on| notify.doctor_fails = on,
            k,
        ),
        toggle_row(
            window,
            "doctor-warns",
            "A doctor check warns",
            notify.doctor_warns,
            |notify, on| notify.doctor_warns = on,
            k,
        ),
        toggle_row(
            window,
            "update-passing",
            "An update PR passes its checks",
            notify.update_passing,
            |notify, on| notify.update_passing = on,
            k,
        ),
        toggle_row(
            window,
            "login-waiting",
            "A setting waits for a logout",
            notify.login_waiting,
            |notify, on| notify.login_waiting = on,
            k,
        ),
    ];
    let click_opens = Picker {
        key: "click-opens",
        label: "Clicking a notification opens",
        image: None,
        options: vec![
            (ClickOpens::Map, "The Map".to_owned()),
            (ClickOpens::Menu, "The menu".to_owned()),
        ],
        current: notify.click_opens,
        choose: |preferences, opens| preferences.notify.click_opens = opens,
    };
    let mut quiet_hours = vec![toggle_row(
        window,
        "quiet-hours",
        "Quiet hours",
        notify.quiet_hours.enabled,
        |notify, on| notify.quiet_hours.enabled = on,
        k,
    )];
    if notify.quiet_hours.enabled {
        let from = TimeField::new(&window.quiet_from)
            .on_edit(|window: &mut SettingsWindow| &mut window.quiet_from)
            .on_commit(|window: &mut SettingsWindow, time| {
                window.edit_time(time, |quiet, time| quiet.from = time);
            });
        let to = TimeField::new(&window.quiet_to)
            .on_edit(|window: &mut SettingsWindow| &mut window.quiet_to)
            .on_commit(|window: &mut SettingsWindow, time| {
                window.edit_time(time, |quiet, time| quiet.to = time);
            });
        quiet_hours.push(time_row(window, "quiet-from", "From", from, k));
        quiet_hours.push(time_row(window, "quiet-to", "To", to, k));
    }
    vec![
        section("rules", Some("Notify when"), rules, None, k),
        section("click", None, [click_opens.row(window, k)], None, k),
        section(
            "quiet",
            None,
            quiet_hours,
            Some(footnote(
                "What happens in quiet hours is not announced later.",
                k,
            )),
            k,
        ),
    ]
}

/// A group of rows under an optional title, over an optional footnote.
fn section(
    key: &str,
    title: Option<&str>,
    rows: impl IntoIterator<Item = El>,
    note: Option<El>,
    k: &Kit,
) -> El {
    let mut group = col()
        .key("group")
        .w_full()
        .radius(k.radius.xl)
        .fill(k.c.bg_base)
        .border(1.0, k.c.border_muted);
    for (index, row) in rows.into_iter().enumerate() {
        if index > 0 {
            group = group.child(separator(k).mx(ROW_INSET).key(format!("line-{index}")));
        }
        group = group.child(row);
    }
    let title = title.map(|title| {
        text(title)
            .key("title")
            .font(semibold(k.ty.ui))
            .color(k.c.text_base)
            .pl(ROW_INSET)
    });
    col()
        .key(key)
        .w_full()
        .gap(6.0)
        .children(title)
        .child(group)
        .children(note)
}

fn row_of(key: &str, label: &str, control: El, k: &Kit) -> El {
    row()
        .key(format!("row-{key}"))
        .w_full()
        .min_h(ROW)
        .px(ROW_INSET)
        .gap(12.0)
        .center_y()
        .justify_between()
        // The control says its own name.
        .child(text(label).font(k.ty.ui).color(k.c.text_base).a11y_hidden())
        .child(control)
}

/// A row that picks one of a few values from a native pop-up menu.
struct Picker<'a, T> {
    key: &'static str,
    label: &'static str,
    /// Shown before the chosen title.
    image: Option<&'a Image>,
    /// Each value with its title; no two titles are the same.
    options: Vec<(T, String)>,
    current: T,
    choose: fn(&mut Preferences, T),
}

impl<T: Clone + PartialEq + 'static> Picker<'_, T> {
    fn row(self, window: &SettingsWindow, k: &Kit) -> El {
        let Picker {
            key,
            label,
            image,
            options,
            current,
            choose,
        } = self;
        let chosen = options
            .iter()
            .find(|(value, _)| *value == current)
            .map(|(_, title)| title.clone())
            .unwrap_or_default();
        let titles: Vec<&str> = options.iter().map(|(_, title)| title.as_str()).collect();
        let mut field = Select::new(key, &titles)
            .label(label)
            .current(Some(&chosen))
            .disabled(window.problem.is_some());
        if let Some(image) = image {
            field = field.leading(el().size(ICON, ICON).pixels(image.pixels()));
        }
        let field = field
            .on_toggle_tx(move |_: &mut SettingsWindow, tx| {
                let titles = options.iter().map(|(_, title)| (title, title));
                let menu = PopupMenu::picker(titles, &chosen);
                let options = options.clone();
                tx.popup_menu(
                    menu,
                    trigger_key(key),
                    move |window: &mut SettingsWindow, picked, _| {
                        let picked = options
                            .into_iter()
                            .find(|(_, title)| picked == Some(title.as_str()));
                        if let Some((value, _)) = picked {
                            window.edit(|preferences| choose(preferences, value));
                        }
                    },
                );
            })
            .trigger(k);
        row_of(key, label, field, k)
    }
}

fn toggle_row(
    window: &SettingsWindow,
    key: &str,
    label: &str,
    on: bool,
    set: fn(&mut Notify, bool),
    k: &Kit,
) -> El {
    let switch = Switch::new(on)
        .label(label)
        .hide_label()
        .disabled(window.problem.is_some())
        .on_toggle(move |window: &mut SettingsWindow| {
            window.edit(|preferences| set(&mut preferences.notify, !on));
        })
        .build(k)
        .key(key.to_owned());
    row_of(key, label, switch, k)
}

fn time_row(window: &SettingsWindow, key: &str, label: &str, field: TimeField, k: &Kit) -> El {
    let width = match k.hour_cycle() {
        HourCycle::H12 => 92.0,
        HourCycle::H24 => 66.0,
    };
    let field = field
        .key(key)
        .label(label)
        .allow_empty(false)
        .leading_icon(false)
        .width(Some(width))
        .height(24.0)
        .disabled(window.problem.is_some())
        .build(k);
    row_of(key, label, field, k)
}

fn saved_in(window: &SettingsWindow, k: &Kit) -> El {
    row()
        .key("saved-in")
        .w_full()
        .px(ROW_INSET)
        .gap(4.0)
        .center_y()
        .child(
            text(format!("Saved in {}", window.file()))
                .key("file")
                .font(k.ty.small.lh(NOTE_LINE))
                .color(k.c.text_muted)
                .selectable(true)
                .truncate_middle()
                .grow(1.0)
                .shrink()
                .min_w(0.0),
        )
        .child(
            Link::new("Open File")
                .font(k.ty.small.lh(NOTE_LINE))
                .on_press(SettingsWindow::open_preferences)
                .build(k)
                .key("open-file"),
        )
}

fn footnote(note: &str, k: &Kit) -> El {
    text(note)
        .key("note")
        .font(k.ty.small.lh(NOTE_LINE))
        .color(k.c.text_muted)
        .wrap()
        .px(ROW_INSET)
}

fn separator(k: &Kit) -> El {
    el().h(1.0).fill(k.c.border_muted).a11y_hidden()
}

fn semibold(style: TextStyle) -> TextStyle {
    TextStyle {
        weight: 600.0,
        ..style
    }
}

fn every(minutes: u64) -> String {
    match minutes {
        60 => "Every hour".to_owned(),
        minutes => format!("Every {minutes} minutes"),
    }
}

/// The declared names, each its own title.
fn names<'a>(names: impl Iterator<Item = &'a String>) -> Vec<(NonEmpty, String)> {
    names
        .filter_map(|name| Some((NonEmpty::try_from(name.clone()).ok()?, name.clone())))
        .collect()
}
