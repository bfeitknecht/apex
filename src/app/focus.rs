//! Keyboard focus: the order that Tab walks through.

use super::{App, View};
use crate::content;
use crate::ui::{self, PortfolioPage};
use crate::visuals::VISUALS;

/// The item that Enter activates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Logo,
    /// Index into `content::profile().links`.
    Destination(usize),
    /// Index into `PortfolioPage::links`.
    Link(usize),
}

impl Focus {
    /// The Tab order is a ring: the logo, the destinations, the page links.
    fn from_position(position: usize, destinations: usize) -> Self {
        match position {
            0 => Self::Logo,
            p if p <= destinations => Self::Destination(p - 1),
            p => Self::Link(p - 1 - destinations),
        }
    }

    fn position(self, destinations: usize) -> usize {
        match self {
            Self::Logo => 0,
            Self::Destination(slot) => 1 + slot,
            Self::Link(index) => 1 + destinations + index,
        }
    }

    fn step(current: Option<Self>, reverse: bool, destinations: usize, links: usize) -> Self {
        let count = 1 + destinations + links;
        let position = match (current, reverse) {
            (None, false) => 0,
            (None, true) => count - 1,
            (Some(focus), false) => (focus.position(destinations) + 1) % count,
            (Some(focus), true) => (focus.position(destinations) + count - 1) % count,
        };
        Self::from_position(position, destinations)
    }
}

impl App {
    /// Move the focus, or the highlighted entry of the hidden menu.
    pub fn focus_link(&mut self, reverse: bool) {
        self.clear_hover();
        if self.help {
            return;
        }
        match self.view {
            View::Visuals => {
                let count = VISUALS.len();
                let step = if reverse { count - 1 } else { 1 };
                self.menu = (self.menu + step) % count;
            }
            View::Portfolio(_) => {
                let page = self.page();
                let destinations = content::profile().links.len();
                let next = Focus::step(self.focus, reverse, destinations, page.links.len());
                if let Focus::Link(index) = next {
                    self.reveal(&page, page.links[index].row);
                }
                self.focus = Some(next);
            }
            _ => {}
        }
    }

    /// Scroll as little as possible to show `row`.
    fn reveal(&mut self, page: &PortfolioPage, row: usize) {
        let requested = if row >= page.footer_start {
            page.max_scroll()
        } else if row < self.scroll_offset {
            row
        } else if row >= self.scroll_offset + page.viewport {
            row + 1 - page.viewport
        } else {
            self.scroll_offset
        };
        self.set_scroll(requested);
    }

    /// Enter: open a visual or a document, or return the URL to open.
    pub fn activate(&mut self) -> Option<&'static str> {
        if !self.help && self.view == View::Visuals {
            self.open(VISUALS[self.menu.min(VISUALS.len() - 1)]);
            return None;
        }
        match self.focus? {
            Focus::Logo => {
                self.activate_logo();
                None
            }
            Focus::Destination(slot) => destination_url(slot),
            Focus::Link(index) => self.activate_link(index),
        }
    }

    /// The logo goes to the top, and to the hidden menu on the third tap.
    pub(super) fn activate_logo(&mut self) {
        if self.logo.tap(super::clock::now_ms()) {
            self.select_section(ui::section_count());
        } else {
            self.select_section(0);
            self.focus = Some(Focus::Logo);
        }
    }

    pub(super) fn activate_link(&mut self, index: usize) -> Option<&'static str> {
        if self.help || !matches!(self.view, View::Portfolio(_)) {
            return None;
        }
        let target = self.page().links.get(index)?.target;
        match target {
            ui::LinkTarget::Help => {
                self.help = true;
                self.clear_hover();
                None
            }
            // The browser opens the served file instead.
            ui::LinkTarget::Document(document) if !cfg!(target_arch = "wasm32") => {
                self.document_scroll = 0;
                self.view = View::Document(document);
                self.clear_hover();
                None
            }
            _ => Some(target.url()).filter(|url| !url.is_empty()),
        }
    }
}

pub(super) fn destination_url(slot: usize) -> Option<&'static str> {
    content::profile().links.get(slot).map(|link| link.url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_visits_everything_once_in_both_directions() {
        for reverse in [false, true] {
            let mut focus = None;
            let mut seen = Vec::new();
            for _ in 0..6 {
                focus = Some(Focus::step(focus, reverse, 2, 3));
                seen.push(focus.unwrap());
            }
            let mut expected = vec![
                Focus::Logo,
                Focus::Destination(0),
                Focus::Destination(1),
                Focus::Link(0),
                Focus::Link(1),
                Focus::Link(2),
            ];
            if reverse {
                expected.reverse();
            }
            assert_eq!(seen, expected);
            assert_eq!(Focus::step(focus, reverse, 2, 3), expected[0]);
        }
    }
}
