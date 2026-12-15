//! The Map page: sidebar sections, grouped list and item rows.

use rune::{Align, Color, Cx, El, ScrollSpec, col, el, row, text};
use rune_kit::shell::{self, Sidebar, SidebarRow, SidebarToggle, SplitView, Toolbar};
use rune_kit::{Badge, BadgeVariant, IconButton, IconButtonVariant, Kit, TextInput, glyphs};

use super::Window;
use super::detail::detail;
use crate::map::{Item, Section};
use crate::report::{DoctorRow, Verdict};

pub(super) fn view(window: &Window, cx: &mut Cx<Window>) -> El {
    let k = Kit::neutral(cx.system_dark());
    let query = window.query();
    let shown = crate::map::visible(&window.items, window.section, query);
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
    for (section, group, members) in crate::map::grouped(shown) {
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
    let counts = crate::map::source_counts(shown);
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
