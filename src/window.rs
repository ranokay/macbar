//! The Rune window ([ADR 0020](https://github.com/ranokay/dotfiles/blob/main/docs/adr/0020-macbar.md)):
//! the Map with its sidebar, grouped list and detail pane; the read-only
//! Settings window; and About. All three share one light-or-dark theme and
//! only read; the one thing they open is a declaring file in the configured
//! editor, plus the About links.

use std::ffi::{OsStr, OsString};
use std::io;
use std::path::PathBuf;

use rune::{
    Align, AppHandle, Color, Cx, El, KeyEvent, QuitReason, QuitResponse, ScrollSpec, TextEdit, Tx,
    col, el, row, text,
};
use rune_kit::shell::{self, PaneState, Sidebar, SidebarRow, SidebarToggle, SplitView, Toolbar};
use rune_kit::{Badge, BadgeVariant, IconButton, IconButtonVariant, Kit, TextInput, glyphs};

use crate::inventory::Inventory;
use crate::mac::Reading;
use crate::map::{self, Item, Section};
use crate::place;
use crate::report::{DoctorRow, Status, Verdict};
use crate::settings::{Editor, Settings};

mod about;
mod detail;
mod settings;
mod style;
use detail::detail;

/// Runs the configured editor CLI with these arguments and returns once it
/// started. Given the app, it reports a later failure back through
/// [`Window::open_failed`]. A no-op in tests and renders.
pub type OpenFile = fn(&Editor, &[OsString], Option<AppHandle<Window>>) -> io::Result<()>;

/// Opens a URL or file with the system's `/usr/bin/open`.
pub type OpenExternal = fn(&OsStr);

pub const SIZE: (f32, f32) = (1100.0, 700.0);
pub const MIN_SIZE: (f32, f32) = (760.0, 460.0);
pub const ABOUT_SIZE: (f32, f32) = (360.0, 356.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Map,
    Settings,
    About,
}

impl Page {
    pub fn size(self, tab: SettingsTab) -> (f32, f32) {
        match self {
            Page::Map => SIZE,
            Page::Settings => tab.size(),
            Page::About => ABOUT_SIZE,
        }
    }

    pub fn min_size(self, tab: SettingsTab) -> (f32, f32) {
        match self {
            Page::Map => MIN_SIZE,
            Page::Settings | Page::About => self.size(tab),
        }
    }

    pub fn max_size(self, tab: SettingsTab) -> Option<(f32, f32)> {
        match self {
            Page::Map => None,
            Page::Settings | Page::About => Some(self.size(tab)),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsTab {
    General,
    Notifications,
    Actions,
}

impl SettingsTab {
    pub const ALL: [SettingsTab; 3] = [
        SettingsTab::General,
        SettingsTab::Notifications,
        SettingsTab::Actions,
    ];

    pub fn id(self) -> &'static str {
        match self {
            SettingsTab::General => "general",
            SettingsTab::Notifications => "notifications",
            SettingsTab::Actions => "actions",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            SettingsTab::General => "General",
            SettingsTab::Notifications => "Notifications",
            SettingsTab::Actions => "Actions",
        }
    }

    /// The Settings window's size while this tab is shown; each tab's height
    /// fits its form, as the prototype's did.
    pub fn size(self) -> (f32, f32) {
        match self {
            SettingsTab::General => (560.0, 316.0),
            SettingsTab::Notifications => (560.0, 300.0),
            SettingsTab::Actions => (560.0, 380.0),
        }
    }
}

pub struct Window {
    pub checkout: PathBuf,
    pub settings: Settings,
    pub page: Page,
    pub settings_tab: SettingsTab,
    /// The `--log` file the About window's Log link opens, when given.
    pub log: Option<PathBuf>,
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
    /// The editor arguments last run for the selected item or the settings file.
    pub last_opened: Option<Vec<OsString>>,
    /// Why that editor run failed, shown under the button that started it.
    pub open_error: Option<String>,
    pub open_file: OpenFile,
    pub open_external: OpenExternal,
    /// The running app, to hide the Dock icon again when the window closes.
    pub app: Option<AppHandle<Window>>,
}

fn ignore_external(_: &OsStr) {}

impl Window {
    pub fn new(checkout: PathBuf, settings: Settings, open_file: OpenFile) -> Window {
        let mut window = Window {
            checkout,
            settings,
            page: Page::Map,
            settings_tab: SettingsTab::General,
            log: None,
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
            open_external: ignore_external,
            app: None,
        };
        window.rebuild();
        window
    }

    /// Shows a page, resizing the window for the Settings and About dialogs.
    pub fn show_page(&mut self, page: Page, tx: &mut Tx) {
        let changed = self.page != page;
        self.page = page;
        if changed {
            self.last_opened = None;
            self.open_error = None;
            self.apply_page_size(tx);
            if page != Page::Map {
                tx.center_window();
            }
        }
    }

    pub fn show_tab(&mut self, tab: SettingsTab, tx: &mut Tx) {
        let changed = self.settings_tab != tab;
        if changed {
            self.last_opened = None;
            self.open_error = None;
        }
        self.settings_tab = tab;
        if changed && self.page == Page::Settings {
            self.apply_page_size(tx);
            tx.center_window();
        }
    }

    fn apply_page_size(&self, tx: &mut Tx) {
        let tab = self.settings_tab;
        let size = self.page.size(tab);
        tx.set_window_size_limits(Some(self.page.min_size(tab)), self.page.max_size(tab));
        tx.resize_window_instant(size);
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

    /// Whether a section's data has been read, so its count means something.
    fn read(&self, section: Section) -> bool {
        match section {
            Section::Status => self.status.is_some() || self.doctor.is_some(),
            _ => matches!(self.inventory, Some(Ok(_))),
        }
    }

    pub fn selected_item(&self) -> Option<&Item> {
        let key = self.selected.as_deref()?;
        self.items.iter().find(|item| item.key == key)
    }

    pub fn open_selected(&mut self) {
        let editor = self.settings.editor.clone();
        let Some(args) = self
            .selected_item()
            .and_then(|item| place::editor_args(&self.checkout, &item.origin, &editor))
        else {
            return;
        };
        self.run_editor(&editor, args);
    }

    /// Opens the dotfiles file that declares macbar's settings.
    pub fn edit_declared(&mut self) {
        let editor = self.settings.editor.clone();
        let path = self.checkout.join(&self.settings.declared_in);
        let args = place::file_args(path, None, &editor);
        self.run_editor(&editor, args);
    }

    fn run_editor(&mut self, editor: &Editor, args: Vec<OsString>) {
        self.open_error = (self.open_file)(editor, &args, self.app.clone())
            .err()
            .map(|err| format!("{} did not start: {err}", editor.label_command()));
        self.last_opened = Some(args);
    }

    /// Records that the editor with `args` failed after it started. A failure
    /// for a file no longer shown is dropped; returns whether it was shown.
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
    if window.page != Page::Map {
        return false;
    }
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
    match window.page {
        Page::Map => map_view(window, cx),
        Page::Settings => settings::view(window, cx),
        Page::About => about::view(window, cx),
    }
}

fn map_view(window: &Window, cx: &mut Cx<Window>) -> El {
    let k = Kit::neutral(cx.system_dark());
    let query = window.query();
    let shown = map::visible(&window.items, window.section, query);
    let title = match (query.is_empty(), shown.len()) {
        (true, _) => window.section.title().to_owned(),
        (false, 1) => "1 result".to_owned(),
        (false, count) => format!("{count} results"),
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
        // At the sidebar's trailing edge while it is open, level with the
        // toolbar, so the traffic lights and the toggle frame the sidebar.
        .sidebar_toggle(SidebarToggle::new().in_header())
        .titlebar_inset(cx.titlebar_inset())
        .frame_inset(8.0)
        .toolbar_in_panel()
        // The rows' inset is here rather than the sidebar's own, so the toggle,
        // which keeps clear of `end`, lines up with the rows' highlight.
        .sidebar_padding(26.0, 18.0)
        .build(&k)
}

fn sidebar(window: &Window, k: &Kit) -> El {
    let query = window.query();
    let sections = Section::ALL.map(|section| {
        let matches = window
            .items
            .iter()
            .filter(move |item| item.section == section && item.matches(query));
        let count = window.read(section).then(|| matches.clone().count());
        let attention = matches.clone().any(|item| item.finding.is_some());
        (section, count, attention)
    });
    let digits = sections
        .iter()
        .filter_map(|(_, count, _)| count.map(|count| count.to_string().len()))
        .max()
        .unwrap_or(1);
    sections
        .into_iter()
        .fold(
            Sidebar::new().label("Map").inset(0.0),
            |sidebar, (section, count, attention)| {
                let row = SidebarRow::new(section.title())
                    .height(32.0)
                    .trailing(section_mark(count, attention, digits, k))
                    .selected(query.is_empty() && window.section == section)
                    .on_select(move |window: &mut Window, _| window.show_section(section))
                    .build(k)
                    .description(match (count, attention) {
                        (Some(count), true) => format!("{count}, needs attention"),
                        (Some(count), false) => count.to_string(),
                        (None, _) => "not read yet".to_owned(),
                    });
                sidebar.child(row.key(format!("section:{}", section.id())))
            },
        )
        .build(k)
}

/// A section's count, right-aligned in tabular figures in a column as wide as
/// the widest count, with the attention dot in a column of its own before it:
/// the counts line up whether or not a row has a dot, and so do the dots. A
/// section not read yet has no count rather than a misleading 0.
fn section_mark(count: Option<usize>, attention: bool, digits: usize, k: &Kit) -> El {
    let dot = el().key("attention").size(7.0, 7.0).radius(3.5);
    let dot = if attention {
        dot.fill(k.c.warning.icon)
    } else {
        dot
    };
    #[expect(clippy::cast_precision_loss, reason = "a count has a few digits")]
    let width = digits as f32 * TABULAR_DIGIT * k.ty.small.size;
    row().gap(8.0).center_y().a11y_hidden().child(dot).child(
        text(count.map(|count| count.to_string()).unwrap_or_default())
            .key("count")
            .font(k.ty.small)
            .font_features([(*b"tnum", 1)])
            .color(k.c.text_faint)
            .align(Align::End)
            .w(width),
    )
}

/// A tabular figure's advance as a share of the font size, with room to spare.
const TABULAR_DIGIT: f32 = 0.65;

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
        .gap(14.0);
    let query = window.query();
    if query.is_empty()
        && let Some(counts) = counts(shown, k)
    {
        list = list.child(counts);
    }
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

/// The shown apps' or agents' sources, as badges; none for a section whose
/// items have no source.
fn counts(shown: &[&Item], k: &Kit) -> Option<El> {
    let counts = map::source_counts(shown);
    (!counts.is_empty()).then(|| {
        counts.into_iter().fold(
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
    })
}

/// A line in place of the list, indented like the group headings.
fn note(message: &str, k: &Kit) -> El {
    text(message.to_owned())
        .font(k.ty.body)
        .color(k.c.text_muted)
        .wrap()
        .px(8.0)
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

fn first_line(text: &str) -> String {
    text.lines().next().unwrap_or_default().to_owned()
}
