use std::ops::Range;

use ratatui::buffer::Buffer;
use ratatui::style::{Modifier, Style};

use super::portfolio::{BODY_X, FIXED_SECTIONS};
use super::theme::{
    hyperlink, put, put_heading, put_selected, put_styled, ruler, DIM, INK, MUTED, PAPER, SHOW_URLS,
};
use crate::app::{App, Focus, Target};
use crate::content::{self, Link};

const SECTIONS: [&str; FIXED_SECTIONS] = ["about", "projects", "contact"];

/// Follows the label of a link to another site. `brand/build.py` adds it to the font.
const EXTERNAL: char = '↗';

/// Every item of the bar and its full label, in order.
fn items() -> Vec<(NavItem, String)> {
    let sections = SECTIONS
        .iter()
        .enumerate()
        .map(|(index, label)| (NavItem::Section(index), label.to_string()));
    let destinations = content::PROFILE
        .links
        .iter()
        .enumerate()
        .map(|(slot, link)| {
            let label = match link.is_subdomain() {
                true => format!("{}{EXTERNAL}", link.nav),
                false => link.nav.to_string(),
            };
            (NavItem::Destination(slot), label)
        });
    sections.chain(destinations).collect()
}

fn initial(label: &str) -> String {
    label
        .chars()
        .find(|c| c.is_alphanumeric())
        .into_iter()
        .collect()
}

/// The row and the columns of the logo, and the rows above the page.
pub const LOGO_ROW: usize = 1;
pub const LOGO_COLUMNS: Range<usize> = 2..4;
pub const HEADER_ROWS: usize = 3;

/// The first label starts here, and ` | ` follows every label.
const FIRST_COLUMN: usize = 7;
const SEPARATOR: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavItem {
    /// A portfolio section.
    Section(usize),
    /// Index into `PROFILE.links`.
    Destination(usize),
}

/// A label in the top bar and its columns.
#[derive(Clone, Debug)]
pub struct NavEntry {
    pub item: NavItem,
    pub label: String,
    pub start: usize,
    pub end: usize,
}

/// The entries of the top bar.
pub fn nav_entries() -> Vec<NavEntry> {
    let mut start = FIRST_COLUMN;
    items()
        .into_iter()
        .map(|(item, label)| {
            let end = start + label.chars().count();
            let entry = NavEntry {
                item,
                label,
                start,
                end,
            };
            start = end + SEPARATOR;
            entry
        })
        .collect()
}

/// Whether the top bar fits `width`. The rail replaces it otherwise.
pub fn bar_fits(width: usize) -> bool {
    nav_entries()
        .last()
        .is_some_and(|last| last.end + 1 < width)
}

/// The entry at column `x`.
pub fn nav_item_at(x: usize) -> Option<NavItem> {
    nav_entries()
        .into_iter()
        .find(|entry| (entry.start..entry.end).contains(&x))
        .map(|entry| entry.item)
}

/// Whether `item` lights up while `section` is in view: a section from
/// `content` lights the destinations it links to.
fn lights_up(item: NavItem, section: usize) -> bool {
    match item {
        NavItem::Section(index) => index == section,
        NavItem::Destination(slot) => {
            let label = content::PROFILE.links[slot].label;
            let sections = content::PROFILE.sections;
            section
                .checked_sub(FIXED_SECTIONS)
                .and_then(|index| sections.get(index))
                .is_some_and(|section| section.links.iter().any(|mark| mark.word == label))
        }
    }
}

fn draw_logo(f: &mut Buffer, app: &App) {
    // As the brand mark, in every scheme: a white caret on black, a black @ on white.
    let mut caret = Style::default()
        .fg(PAPER)
        .bg(INK)
        .add_modifier(Modifier::BOLD);
    if app.focus == Some(Focus::Logo) {
        caret = caret.add_modifier(Modifier::UNDERLINED);
    }
    let at = caret.add_modifier(Modifier::REVERSED);
    if f.area.width as usize >= LOGO_COLUMNS.end {
        put_styled(f, LOGO_COLUMNS.start, LOGO_ROW, "^", caret);
        put_styled(f, LOGO_COLUMNS.start + 1, LOGO_ROW, "@", at);
    }
}

/// The items that the focus and the pointer light up.
fn active_items(app: &App) -> (Option<NavItem>, Option<NavItem>) {
    // The focused logo also lights the first section.
    let focused = match app.focus {
        Some(Focus::Logo) => Some(NavItem::Section(0)),
        Some(Focus::Destination(slot)) => Some(NavItem::Destination(slot)),
        _ => None,
    };
    let hovered = match app.hovered {
        Some(Target::Nav(item)) => Some(item),
        _ => None,
    };
    (focused, hovered)
}

/// The width of the rail. The gutter line follows it.
pub const RAIL_WIDTH: usize = 5;
/// The screen row of the first item, and the rows per item.
const RAIL_ROW: usize = HEADER_ROWS;
const RAIL_STEP: usize = 2;

/// The logo, the current heading and the divider, above the rail and the page.
pub fn draw_header(f: &mut Buffer, app: &App) {
    draw_logo(f, app);
    put(f, RAIL_WIDTH, LOGO_ROW, "|", DIM);
    put_heading(
        f,
        BODY_X,
        LOGO_ROW,
        app.page().heading_at(app.scroll_offset),
    );
    let width = (f.area.width as usize).saturating_sub(1);
    put(f, 1, LOGO_ROW + 1, &ruler(width, [RAIL_WIDTH - 1]), DIM);
}

/// The navigation in `rows`, below the header: one letter per item with a divider
/// below it, and the gutter line. Only the text of the page scrolls.
pub fn draw_rail(f: &mut Buffer, app: &App, rows: Range<usize>) {
    for y in rows.clone() {
        put(f, RAIL_WIDTH, y, "|", DIM);
    }
    let (focused, hovered) = active_items(app);
    for (index, (item, label)) in items().iter().enumerate() {
        let current = lights_up(*item, app.nav_index());
        let selected = current || hovered == Some(*item) || focused == Some(*item);
        let y = rows.start + index * RAIL_STEP;
        if y + 1 < rows.end {
            put(f, 1, y + 1, &ruler(RAIL_WIDTH, [RAIL_WIDTH - 1]), DIM);
        }
        if y >= rows.end {
            break;
        }
        if current {
            put_selected(f, LOGO_COLUMNS.start, y, "*", true);
        }
        put_selected(f, LOGO_COLUMNS.end - 1, y, &initial(label), selected);
    }
}

/// The item at row `y`. `None` above the first item: the logo.
pub fn rail_item_at(y: usize) -> Option<Option<NavItem>> {
    match y.checked_sub(RAIL_ROW) {
        None => Some(None),
        Some(rows) => items().get(rows / RAIL_STEP).map(|(item, _)| Some(*item)),
    }
}

/// The section that the navigation label `slug` belongs to.
pub fn section_named(slug: &str) -> Option<usize> {
    let (item, _) = items()
        .into_iter()
        .find(|(_, label)| label.trim_end_matches(EXTERNAL) == slug)?;
    section_of(item)
}

/// The navigation label of `section`, without the mark of an external link.
pub(super) fn section_label(section: usize) -> String {
    items()
        .into_iter()
        .find(|(item, _)| lights_up(*item, section))
        .map_or_else(String::new, |(_, label)| {
            label.trim_end_matches(EXTERNAL).to_string()
        })
}

/// The section that lights `item` up.
pub fn section_of(item: NavItem) -> Option<usize> {
    (0..super::section_count()).find(|&section| lights_up(item, section))
}

/// The logo, the top bar and the rule under it.
pub(super) fn draw(f: &mut Buffer, app: &App) {
    let width = f.area.width as usize;
    draw_logo(f, app);
    put(f, FIRST_COLUMN - 2, LOGO_ROW, "|", DIM);
    let (focused, hovered) = active_items(app);
    let section = app.nav_index();
    let entries = nav_entries();
    for entry in &entries {
        let selected = lights_up(entry.item, section)
            || hovered == Some(entry.item)
            || focused == Some(entry.item);
        put_selected(f, entry.start, LOGO_ROW, &entry.label, selected);
        put(f, entry.end + 1, LOGO_ROW, "|", DIM);
        let link = match entry.item {
            NavItem::Destination(slot) => Some(content::PROFILE.links[slot]),
            NavItem::Section(_) => None,
        };
        if let Some(Link { url, .. }) = link.filter(Link::is_subdomain) {
            if SHOW_URLS && focused.or(hovered) == Some(entry.item) {
                put(f, 8, HEADER_ROWS, url, MUTED);
            }
            hyperlink(f, entry.start, LOGO_ROW, entry.end - entry.start, url);
        }
    }
    if width > 4 {
        let marks = std::iter::once(4).chain(entries.iter().map(|entry| entry.end));
        put(f, 1, 2, &ruler(width - 1, marks), DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::section_count;

    #[test]
    fn the_bar_needs_room_for_every_label() {
        let end = nav_entries().last().unwrap().end;
        assert!(bar_fits(80));
        assert!(bar_fits(end + 2));
        assert!(!bar_fits(end + 1));
    }

    #[test]
    fn sections_light_up_their_entries() {
        let lit = |section: usize| -> Vec<String> {
            nav_entries()
                .into_iter()
                .filter(|entry| lights_up(entry.item, section))
                .map(|entry| entry.label)
                .collect()
        };
        assert_eq!(lit(0), ["about"]);
        assert_eq!(lit(2), ["contact"]);
        assert_eq!(lit(3), ["work"]);
        assert_eq!(lit(4), ["blog↗"]);
        assert_eq!(lit(5), ["gallery↗"]);
        assert!(lit(section_count()).is_empty(), "the colony lights nothing");
    }

    #[test]
    fn labels_name_their_sections() {
        let slugs = ["about", "projects", "contact", "work", "blog", "gallery"];
        for (section, slug) in slugs.into_iter().enumerate() {
            assert_eq!(section_named(slug), Some(section));
            assert_eq!(section_label(section), slug);
        }
        for unknown in ["", "cv", "keys", "blog↗"] {
            assert_eq!(section_named(unknown), None);
        }
    }

    #[test]
    fn entries_hit_their_own_columns() {
        for entry in nav_entries() {
            assert_eq!(nav_item_at(entry.start), Some(entry.item));
            assert_eq!(nav_item_at(entry.end - 1), Some(entry.item));
            assert_eq!(nav_item_at(entry.end), None);
        }
    }
}
