//! The top navigation bar: labels, hit ranges and their terminal widths.
//!
//! The three section names belong to the dynamic version. The destinations after them come
//! from `content`, so a renamed link in `content/profile.toml` renames the top
//! bar too.

use ratatui::style::Modifier;
use ratatui::Frame;

use super::portfolio::FIXED_SECTIONS;
use super::theme::{
    hyperlink, put, put_selected, put_styled, ruler, text_style, DIM, MUTED, SHOW_URLS, WHITE,
};
use crate::app::{App, Focus, Target};
use crate::content;

/// Sections that have a label in the bar.
const TAB_COUNT: usize = 3;

/// Section label sets, widest first.
const SECTIONS: [[&str; TAB_COUNT]; 4] = [
    ["about", "projects", "contact"],
    ["about", "proj", "cont"],
    ["abt", "prj", "cnt"],
    ["a", "p", "c"],
];

/// How a destination label (`cv`, `blog`, `gallery`) is shortened. Labels of
/// four characters or fewer (`cv`, `blog`) never change.
#[derive(Clone, Copy)]
enum Destination {
    /// `(gallery)`
    Full,
    /// `(glry)`: the first letter, then the consonants, repeats dropped.
    Short,
    /// `glry`: no parentheses.
    Bare,
    /// `g`: the first letter. The narrowest phones need these columns.
    Initial,
}

/// The tiers, widest first. A narrower viewport takes the first tier that fits.
const TIERS: [(usize, Destination); 7] = [
    (0, Destination::Full),
    (1, Destination::Full),
    (1, Destination::Short),
    (2, Destination::Short),
    (3, Destination::Short),
    (3, Destination::Bare),
    (3, Destination::Initial),
];

/// `gallery` -> `glry`: keep the first letter, drop the vowels after it and
/// collapse repeated letters, at most four characters.
fn abbreviate(label: &str) -> String {
    let mut chars = label.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = vec![first];
    for c in chars {
        if !"aeiou".contains(c) && out.last() != Some(&c) {
            out.push(c);
        }
    }
    out.into_iter().take(4).collect()
}

fn tier_labels(sections: usize, destination: Destination) -> Vec<String> {
    let mut labels: Vec<String> = SECTIONS[sections]
        .iter()
        .map(|label| (*label).to_string())
        .collect();
    for link in content::profile().links {
        let label = link.label;
        let short = || match label.chars().count() {
            0..=4 => label.to_string(),
            _ => abbreviate(label),
        };
        let wrapped = |text: String| match link.is_subdomain() {
            true => format!("({text})"),
            false => text,
        };
        labels.push(match destination {
            Destination::Full => wrapped(label.to_string()),
            Destination::Short => wrapped(short()),
            Destination::Bare => short(),
            Destination::Initial if label.chars().count() <= 4 => label.to_string(),
            Destination::Initial => label.chars().take(1).collect(),
        });
    }
    labels
}

/// The row and the columns of the logo, and the rows above the page.
pub const LOGO_ROW: usize = 1;
pub const LOGO_COLUMNS: std::ops::Range<usize> = 2..4;
pub const HEADER_ROWS: usize = 3;

/// The first label starts here, and ` | ` follows every label.
const FIRST_COLUMN: usize = 7;
const SEPARATOR: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavItem {
    /// A portfolio section.
    Section(usize),
    /// Index into `content::profile().links`.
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

/// The entries of the first tier that fits `width`.
pub fn nav_entries(width: usize) -> Vec<NavEntry> {
    TIERS
        .into_iter()
        .map(|(sections, destination)| lay_out(tier_labels(sections, destination)))
        .find(|entries| entries.last().is_some_and(|last| last.end + 1 < width))
        .unwrap_or_else(|| lay_out(tier_labels(3, Destination::Initial)))
}

fn lay_out(labels: Vec<String>) -> Vec<NavEntry> {
    let mut start = FIRST_COLUMN;
    labels
        .into_iter()
        .enumerate()
        .map(|(index, label)| {
            let end = start + label.chars().count();
            let item = match index.checked_sub(TAB_COUNT) {
                Some(slot) => NavItem::Destination(slot),
                None => NavItem::Section(index),
            };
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

/// The entry at column `x`.
pub fn nav_item_at(width: usize, x: usize) -> Option<NavItem> {
    nav_entries(width)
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
            let label = content::profile().links[slot].label;
            let sections = content::profile().sections;
            section
                .checked_sub(FIXED_SECTIONS)
                .and_then(|index| sections.get(index))
                .is_some_and(|section| section.links.iter().any(|mark| mark.word == label))
        }
    }
}

/// The logo, the top bar and the rule under it.
pub(super) fn draw(f: &mut Frame, app: &App) {
    let width = f.area().width as usize;
    let mut logo = text_style(WHITE).add_modifier(Modifier::REVERSED | Modifier::BOLD);
    if app.focus == Some(Focus::Logo) {
        logo = logo.add_modifier(Modifier::UNDERLINED);
    }
    if width > LOGO_COLUMNS.end - 1 {
        put_styled(f, LOGO_COLUMNS.start, LOGO_ROW, "^@", logo);
    }
    put(f, FIRST_COLUMN - 2, LOGO_ROW, "|", DIM);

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
    let entries = nav_entries(width);
    let section = app.nav_index();
    for entry in &entries {
        let selected = lights_up(entry.item, section)
            || hovered == Some(entry.item)
            || focused == Some(entry.item);
        put_selected(f, entry.start, LOGO_ROW, &entry.label, selected);
        put(f, entry.end + 1, LOGO_ROW, "|", DIM);
    }
    for entry in &entries {
        if let NavItem::Destination(slot) = entry.item {
            let url = content::profile().links[slot].url;
            if SHOW_URLS && focused.or(hovered) == Some(entry.item) {
                put(f, 8, HEADER_ROWS, url, MUTED);
            }
            hyperlink(
                f,
                entry.start,
                LOGO_ROW,
                entry.end - entry.start,
                &content::absolute(url),
            );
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

    #[test]
    fn destinations_shorten_to_consonants_then_initial() {
        assert_eq!(abbreviate("gallery"), "glry");
        let short = tier_labels(3, Destination::Short);
        let bare = tier_labels(3, Destination::Bare);
        let initial = tier_labels(3, Destination::Initial);
        assert!(short.contains(&"(glry)".to_string()));
        assert!(short.contains(&"(blog)".to_string()));
        assert!(bare.contains(&"glry".to_string()));
        assert!(initial.contains(&"g".to_string()));
        assert!(initial.contains(&"blog".to_string()));
        assert!(initial.contains(&"cv".to_string()));
    }

    #[test]
    fn sections_light_up_their_entries() {
        let lit = |section: usize| -> Vec<String> {
            nav_entries(120)
                .into_iter()
                .filter(|entry| lights_up(entry.item, section))
                .map(|entry| entry.label)
                .collect()
        };
        assert_eq!(lit(0), ["about"]);
        assert_eq!(lit(2), ["contact"]);
        assert_eq!(lit(3), ["cv"]);
        assert_eq!(lit(4), ["(blog)"]);
        assert_eq!(lit(5), ["(gallery)"]);
        assert!(
            lit(super::super::section_count()).is_empty(),
            "the hidden menu lights nothing"
        );
    }

    #[test]
    fn entries_hit_their_own_columns() {
        for width in 0..140 {
            for entry in nav_entries(width) {
                assert_eq!(nav_item_at(width, entry.start), Some(entry.item));
                assert_eq!(nav_item_at(width, entry.end - 1), Some(entry.item));
                assert_eq!(nav_item_at(width, entry.end), None);
            }
        }
    }
}
