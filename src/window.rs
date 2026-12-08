//! The Map window ([ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)):
//! a sidebar of sections, a grouped list with one search across every section,
//! and a detail pane, drawn with rune-kit's shell in the system's light or dark
//! mode. It only reads; the one thing it opens is the declaring file, with VS
//! Code's `code` on PATH.

use std::ffi::OsString;
use std::io;
use std::path::PathBuf;

use rune::{
    AppHandle, Color, Cx, El, KeyEvent, QuitReason, QuitResponse, ScrollSpec, TextEdit, Tx, col,
    row, text,
};
use rune_kit::shell::{self, PaneState, RowStatus, Sidebar, SidebarRow, SplitView, Toolbar};
use rune_kit::{
    Badge, BadgeVariant, Button, ButtonVariant, IconButton, IconButtonVariant, Kit, TextInput,
    glyphs,
};

use crate::inventory::Inventory;
use crate::mac::Reading;
use crate::map::{self, Item, Section};
use crate::place;
use crate::report::{DoctorRow, Status, Verdict};

/// Runs VS Code's `code` with these arguments and returns once it started.
/// Given the app, it reports a later failure back through
/// [`Window::open_failed`]. A no-op in tests and renders.
pub type OpenFile = fn(&[OsString], Option<AppHandle<Window>>) -> io::Result<()>;

pub const SIZE: (f32, f32) = (1100.0, 700.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 460.0);

pub struct Window {
    pub checkout: PathBuf,
    /// `None` until the first `mac inventory --json` answers.
    pub inventory: Option<Reading<Inventory>>,
    pub status: Option<Reading<Status>>,
    pub doctor: Option<Reading<Vec<DoctorRow>>>,
    pub items: Vec<Item>,
    pub section: Section,
    pub query: TextEdit,
    pub selected: Option<String>,
    pub sidebar: PaneState,
    pub inspector: PaneState,
    /// The `code` arguments last run for the selected item.
    pub last_opened: Option<Vec<OsString>>,
    /// Why that `code` failed, shown under the selected item's button.
    pub open_error: Option<String>,
    pub open_file: OpenFile,
    /// The running app, to hide the Dock icon again when the window closes.
    pub app: Option<AppHandle<Window>>,
}

impl Window {
    pub fn new(checkout: PathBuf, open_file: OpenFile) -> Window {
        let mut window = Window {
            checkout,
            inventory: None,
            status: None,
            doctor: None,
            items: Vec::new(),
            section: Section::Status,
            query: TextEdit::new(""),
            selected: None,
            sidebar: PaneState::new(220.0).range(180.0, 320.0),
            inspector: PaneState::new(340.0).range(260.0, 520.0),
            last_opened: None,
            open_error: None,
            open_file,
            app: None,
        };
        window.rebuild();
        window
    }

    pub fn set_inventory(&mut self, inventory: Reading<Inventory>) {
        self.inventory = Some(inventory);
        self.rebuild();
    }

    /// Takes the refresh thread's latest readings; false when nothing changed.
    pub fn set_signals(
        &mut self,
        status: Option<Reading<Status>>,
        doctor: Option<Reading<Vec<DoctorRow>>>,
    ) -> bool {
        if self.status == status && self.doctor == doctor {
            return false;
        }
        self.status = status;
        self.doctor = doctor;
        self.rebuild();
        true
    }

    fn rebuild(&mut self) {
        let inventory = match &self.inventory {
            Some(Ok(inventory)) => Some(inventory),
            _ => None,
        };
        self.items = map::items(inventory, self.status.as_ref(), self.doctor.as_ref());
        let gone = self
            .selected
            .as_ref()
            .is_some_and(|key| !self.items.iter().any(|item| &item.key == key));
        if gone {
            self.select(None);
        }
    }

    /// Selects an item, or none. What was opened, and why it failed, belong
    /// to the item it was opened for, so they go with the selection.
    pub fn select(&mut self, key: Option<String>) {
        if self.selected != key {
            self.last_opened = None;
            self.open_error = None;
        }
        self.selected = key;
    }

    /// Shows a section's items, which ends a search.
    pub fn show_section(&mut self, section: Section) {
        self.section = section;
        self.query = TextEdit::new("");
        self.select(None);
    }

    pub fn selected_item(&self) -> Option<&Item> {
        let key = self.selected.as_deref()?;
        self.items.iter().find(|item| item.key == key)
    }

    pub fn open_selected(&mut self) {
        let Some(args) = self
            .selected_item()
            .and_then(|item| place::code_args(&self.checkout, &item.origin))
        else {
            return;
        };
        self.open_error = (self.open_file)(&args, self.app.clone())
            .err()
            .map(|err| format!("VS Code's code did not start: {err}"));
        self.last_opened = Some(args);
    }

    /// Records that `code` with `args` failed after it started. A failure for
    /// an item no longer selected is dropped; returns whether it was shown.
    pub fn open_failed(&mut self, args: &[OsString], error: String) -> bool {
        if self.last_opened.as_deref() != Some(args) {
            return false;
        }
        self.open_error = Some(error);
        true
    }

    fn query(&self) -> &str {
        self.query.text.trim()
    }
}

/// Closing the window leaves macbar in the menu bar, without a Dock icon.
pub fn closed(window: &mut Window, _: &mut Tx) {
    if let Some(app) = &window.app {
        app.set_dock_icon(false);
    }
}

/// ⌘Q and the Dock's Quit close the Map: macbar stays in the menu bar, and its
/// menu's Quit ends it. Logout, restart and shutdown still quit.
pub fn quit_request(_: &mut Window, reason: QuitReason, tx: &mut Tx) -> QuitResponse {
    if reason == QuitReason::User {
        tx.close_window();
        QuitResponse::Defer
    } else {
        QuitResponse::Quit
    }
}

pub fn on_key(window: &mut Window, event: &KeyEvent, _: &mut Tx) -> bool {
    if shell::is_sidebar_toggle(event) {
        window.sidebar.toggle();
        return true;
    }
    if event.is_command('f') {
        window.query.focused = true;
        return true;
    }
    false
}

pub fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let k = Kit::neutral(cx.system_dark());
    let query = window.query();
    let shown = map::visible(&window.items, window.section, query);
    let title = if query.is_empty() {
        window.section.title().to_owned()
    } else {
        format!("{} results", shown.len())
    };
    let mut search = TextInput::new(&window.query)
        .placeholder("Search everything")
        .leading_icon(&glyphs::SEARCH)
        .width(Some(280.0));
    if !query.is_empty() {
        search = search.clear_button();
    }
    let search = search
        .on_edit(|window: &mut Window| &mut window.query)
        .on_change(|window: &mut Window, _| window.select(None))
        .build(&k)
        .key("search");
    let inspector_toggle = IconButton::new(&shell::INSPECTOR)
        .variant(IconButtonVariant::GhostMuted)
        .expanded(window.inspector.is_open())
        .label(if window.inspector.is_open() {
            "Hide details"
        } else {
            "Show details"
        })
        .on_press(|window: &mut Window| window.inspector.toggle())
        .build(&k)
        .key("inspector-toggle");
    // A centred title would sit under the search field, so it leads.
    let toolbar = Toolbar::new()
        .leading(
            text(title)
                .key("title")
                .font(k.ty.ui_medium)
                .color(k.c.text_base)
                .truncate(),
        )
        .trailing(
            row()
                .gap(8.0)
                .center_y()
                .child(search)
                .child(inspector_toggle),
        );
    SplitView::new(main(window, &shown, &k))
        .sidebar(
            &window.sidebar,
            |window: &mut Window| &mut window.sidebar,
            sidebar(window, &k),
        )
        .inspector(
            &window.inspector,
            |window: &mut Window| &mut window.inspector,
            detail(window, &k),
        )
        .toolbar(toolbar)
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        .sidebar_padding(18.0, 10.0)
        .build(&k)
}

fn sidebar(window: &Window, k: &Kit) -> El {
    let query = window.query();
    Section::ALL
        .into_iter()
        .fold(Sidebar::new().label("Map"), |sidebar, section| {
            let members = window.items.iter().filter(|item| item.section == section);
            let count = members.clone().filter(|item| item.matches(query)).count();
            let findings = members.filter(|item| item.finding.is_some()).count();
            let mut row = SidebarRow::new(section.title())
                .height(32.0)
                .detail(count.to_string())
                .selected(query.is_empty() && window.section == section)
                .on_select(move |window: &mut Window, _| window.show_section(section));
            if findings > 0 {
                row = row.status(RowStatus::Attention);
            }
            sidebar.child(row.build(k).key(format!("section:{}", section.id())))
        })
        .build(k)
}

fn main(window: &Window, shown: &[&Item], k: &Kit) -> El {
    let c = &k.c;
    let mut list = col()
        .key("list")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .px(16.0)
        .pt(4.0)
        .pb(16.0)
        .gap(14.0)
        .child(counts(window, k));
    let query = window.query();
    match &window.inventory {
        None if window.section != Section::Status || !query.is_empty() => {
            list = list.child(note("Reading mac inventory…", k));
        }
        Some(Err(failure)) if window.section != Section::Status || !query.is_empty() => {
            list = list.child(note(
                &format!("mac inventory failed: {}", failure.reason),
                k,
            ));
        }
        _ => {}
    }
    if shown.is_empty() && !query.is_empty() {
        list = list.child(note(&format!("Nothing matches “{query}”."), k));
    }
    for (section, group, members) in map::grouped(shown) {
        let heading = if query.is_empty() {
            group.to_owned()
        } else {
            format!("{} › {group}", section.title())
        };
        let mut block = col().gap(2.0).child(
            row()
                .gap(6.0)
                .px(8.0)
                .pb(4.0)
                .child(text(heading).font(k.ty.small_medium).color(c.text_muted))
                .child(
                    text(members.len().to_string())
                        .font(k.ty.small)
                        .color(c.text_faint),
                ),
        );
        for item in members {
            block = block.child(item_row(window, item, !query.is_empty(), k));
        }
        list = list.child(block.key(format!("group:{}:{group}", section.id())));
    }
    list
}

fn counts(window: &Window, k: &Kit) -> El {
    map::source_counts(&window.items).into_iter().fold(
        row().key("counts").w_full().flex_wrap().gap(6.0).pb(4.0),
        |bar, (source, count)| {
            bar.child(
                Badge::new(format!("{count} {source}"))
                    .variant(BadgeVariant::Subtle)
                    .build(k)
                    .key(format!("count:{source}")),
            )
        },
    )
}

fn note(message: &str, k: &Kit) -> El {
    text(message.to_owned())
        .font(k.ty.body)
        .color(k.c.text_muted)
        .wrap()
        .key("note")
}

fn item_row(window: &Window, item: &Item, searching: bool, k: &Kit) -> El {
    let c = &k.c;
    let selected = window.selected.as_deref() == Some(item.key.as_str());
    let key = item.key.clone();
    let mut line = row()
        .key(format!("item:{}", item.key))
        .w_full()
        .min_h(30.0)
        .px(8.0)
        .py(5.0)
        .gap(10.0)
        .center_y()
        .radius(6.0)
        .fill(if selected {
            c.layer_02
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if selected { c.layer_02 } else { c.hover })
        .on_press(move |window: &mut Window| window.select(Some(key.clone())))
        .child(dot(item.finding.as_ref(), k))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(1.0)
                .child(
                    text(item.title.clone())
                        .font(k.ty.ui_medium)
                        .color(c.text_base)
                        .truncate(),
                )
                .children(item.description.clone().map(|description| {
                    text(first_line(&description))
                        .font(k.ty.small)
                        .color(c.text_muted)
                        .truncate()
                })),
        );
    if let Some(value) = &item.value {
        line = line.child(
            text(value.clone())
                .font(k.ty.small)
                .color(c.text_muted)
                .truncate()
                .max_w(220.0),
        );
    }
    if searching && let Some(source) = &item.source {
        line = line.child(
            Badge::new(source.clone())
                .variant(BadgeVariant::Subtle)
                .build(k),
        );
    }
    line
}

fn dot(finding: Option<&DoctorRow>, k: &Kit) -> El {
    let fill = finding.map_or(Color::TRANSPARENT, |row| tone(row.status, k));
    row().size(8.0, 8.0).radius(4.0).fill(fill)
}

fn tone(verdict: Verdict, k: &Kit) -> Color {
    match verdict {
        Verdict::Ok => k.c.success.icon,
        Verdict::Warn => k.c.warning.icon,
        Verdict::Fail => k.c.danger.icon,
        Verdict::Unknown => k.c.info.icon,
    }
}

fn detail(window: &Window, k: &Kit) -> El {
    let c = &k.c;
    let pane = col()
        .key("detail")
        .w_full()
        .h_full()
        .scroll(ScrollSpec::default())
        .padding(16.0)
        .gap(14.0);
    let Some(item) = window.selected_item() else {
        return pane.child(
            text("Select an item to see where it is declared and why.")
                .font(k.ty.body)
                .color(c.text_muted)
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
        let at_line = place::code_args(&window.checkout, &item.origin)
            .is_some_and(|args| args.first().is_some_and(|arg| arg == "--goto"));
        let label = if at_line {
            "Open in VS Code"
        } else {
            "Open file in VS Code"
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

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_owned()
}
