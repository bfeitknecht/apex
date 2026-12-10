//! The top navigation bar: labels, hit ranges and their terminal widths.
//!
//! The three section names belong to the dynamic version. The destinations after them come
//! from `content`, so a renamed link in `content/profile.toml` renames the top
//! bar too.

use ratatui::style::{Modifier, Style};
use ratatui::Frame;

use super::portfolio::FIXED_SECTIONS;
use super::theme::{
    hyperlink, put, put_selected, put_styled, ruler, DIM, INK, MUTED, PAPER, SHOW_URLS,
};
use crate::app::{App, Focus, Target};
use crate::content;

/// Sections that have a label in the bar.
const TAB_COUNT: usize = 3;
const SECTIONS: [&str; TAB_COUNT] = ["about", "projects", "contact"];

/// Stands for the entries it hides.
const ELLIPSIS: &str = "...";

/// How much of the bar a narrow viewport keeps, widest first.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tier {
    /// Every label in full.
    Full,
    /// The current entry in full, the others as their first letter.
    Initials,
    /// The current entry in full, its neighbours as `...`.
    Collapsed,
    /// The current entry as its first letter, its neighbours as `...`.
    Narrowest,
}

const TIERS: [Tier; 4] = [Tier::Full, Tier::Initials, Tier::Collapsed, Tier::Narrowest];

/// Every item of the bar and its full label, in order.
fn items() -> Vec<(NavItem, String)> {
    let sections =
        (0..TAB_COUNT).map(|index| (NavItem::Section(index), SECTIONS[index].to_string()));
    let destinations = content::profile()
        .links
        .iter()
        .enumerate()
        .map(|(slot, link)| {
            let label = match link.is_subdomain() {
                true => format!("({})", link.label),
                false => link.label.to_string(),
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

/// The labels of one tier. `current` is the position of the lit item.
fn tier_labels(tier: Tier, current: usize) -> Vec<(NavItem, String)> {
    let items = items();
    let current = current.min(items.len() - 1);
    let short = |(item, label): &(NavItem, String)| (*item, initial(label));
    match tier {
        Tier::Full => items,
        Tier::Initials => items
            .iter()
            .enumerate()
            .map(|(index, entry)| {
                if index == current {
                    entry.clone()
                } else {
                    short(entry)
                }
            })
            .collect(),
        Tier::Collapsed | Tier::Narrowest => {
            let (item, label) = &items[current];
            let label = if tier == Tier::Collapsed {
                label.clone()
            } else {
                initial(label)
            };
            let mut labels = Vec::new();
            // `...` goes to the nearest item it hides.
            if current > 0 {
                labels.push((items[current - 1].0, ELLIPSIS.to_string()));
            }
            labels.push((*item, label));
            if let Some((next, _)) = items.get(current + 1) {
                labels.push((*next, ELLIPSIS.to_string()));
            }
            labels
        }
    }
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

/// The entries of the first tier that fits `width`, while `section` is in view.
pub fn nav_entries(width: usize, section: usize) -> Vec<NavEntry> {
    let current = items()
        .iter()
        .position(|(item, _)| lights_up(*item, section))
        .unwrap_or(0);
    let mut tiers = TIERS
        .iter()
        .map(|&tier| lay_out(tier_labels(tier, current)))
        .peekable();
    loop {
        let entries = tiers.next().expect("TIERS is not empty");
        let fits = entries.last().is_some_and(|last| last.end + 1 < width);
        if fits || tiers.peek().is_none() {
            return entries;
        }
    }
}

fn lay_out(labels: Vec<(NavItem, String)>) -> Vec<NavEntry> {
    let mut start = FIRST_COLUMN;
    labels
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

/// The entry at column `x`.
pub fn nav_item_at(width: usize, section: usize, x: usize) -> Option<NavItem> {
    nav_entries(width, section)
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
    // As the brand mark, in every scheme: a white caret on black, a black @ on white.
    let mut caret = Style::default()
        .fg(PAPER)
        .bg(INK)
        .add_modifier(Modifier::BOLD);
    if app.focus == Some(Focus::Logo) {
        caret = caret.add_modifier(Modifier::UNDERLINED);
    }
    let mut at = caret.add_modifier(Modifier::REVERSED);
    // The pointer over the logo inverts both cells.
    if app.hovered == Some(Target::Logo) {
        (caret, at) = (at, caret);
    }
    if width > LOGO_COLUMNS.end - 1 {
        put_styled(f, LOGO_COLUMNS.start, LOGO_ROW, "^", caret);
        put_styled(f, LOGO_COLUMNS.start + 1, LOGO_ROW, "@", at);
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
    let section = app.nav_index();
    let entries = nav_entries(width, section);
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
    use crate::ui::section_count;

    fn labels(width: usize, section: usize) -> Vec<String> {
        nav_entries(width, section)
            .into_iter()
            .map(|entry| entry.label)
            .collect()
    }

    #[test]
    fn a_narrow_bar_keeps_the_current_entry_in_full() {
        assert_eq!(
            labels(120, 1),
            ["about", "projects", "contact", "cv", "(blog)", "(gallery)"]
        );
        assert_eq!(labels(40, 1), ["a", "projects", "c", "c", "b", "g"]);
        assert_eq!(labels(40, 5), ["a", "p", "c", "c", "b", "(gallery)"]);
        assert_eq!(labels(30, 1), ["...", "projects", "..."]);
        assert_eq!(labels(30, 0), ["about", "..."]);
        assert_eq!(labels(20, 1), ["...", "p", "..."]);
    }

    #[test]
    fn an_ellipsis_goes_to_its_nearest_neighbour() {
        let entries = nav_entries(30, 1);
        assert_eq!(entries[0].item, NavItem::Section(0));
        assert_eq!(entries[2].item, NavItem::Section(2));
    }

    #[test]
    fn sections_light_up_their_entries() {
        let lit = |section: usize| -> Vec<String> {
            nav_entries(120, section)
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
        assert!(lit(section_count()).is_empty(), "the colony lights nothing");
    }

    #[test]
    fn entries_hit_their_own_columns() {
        for section in 0..section_count() {
            for width in 0..140 {
                for entry in nav_entries(width, section) {
                    let at = |x| nav_item_at(width, section, x);
                    assert_eq!(at(entry.start), Some(entry.item));
                    assert_eq!(at(entry.end - 1), Some(entry.item));
                    assert_eq!(at(entry.end), None);
                }
            }
        }
    }
}
