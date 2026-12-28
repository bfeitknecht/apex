//! Pointer input. Hover and click share one hit test.

use super::focus::destination_url;
use super::{App, View};
use crate::ui::{self, NavItem};

/// The item under the pointer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Logo,
    Nav(NavItem),
    /// Index into `PortfolioPage::links`.
    Link(usize),
}

impl App {
    fn target_at(&self, x: usize, y: usize) -> Option<Target> {
        match self.view {
            View::Portfolio(_) if self.page().rail && x < ui::RAIL_WIDTH => {
                ui::rail_item_at(y).map(|item| item.map_or(Target::Logo, Target::Nav))
            }
            View::Portfolio(_) if self.page().rail => self
                .page()
                .link_at(self.scroll_offset, x, y)
                .map(Target::Link),
            View::Portfolio(_) if y == ui::LOGO_ROW && ui::LOGO_COLUMNS.contains(&x) => {
                Some(Target::Logo)
            }
            View::Portfolio(_) | View::Document(_) if y < ui::HEADER_ROWS => {
                ui::nav_item_at(self.width, self.nav_index(), x).map(Target::Nav)
            }
            View::Portfolio(_) => self
                .page()
                .link_at(self.scroll_offset, x, y)
                .map(Target::Link),
            _ => None,
        }
    }

    /// Update the hover state. Returns `true` over a link that lights up.
    /// The logo does not light up: the cell cursor inverts it as any cell.
    pub fn hover(&mut self, x: usize, y: usize) -> bool {
        let active = !self.help && matches!(self.view, View::Portfolio(_));
        self.hovered = self
            .target_at(x, y)
            .filter(|target| active && *target != Target::Logo);
        self.hovered.is_some()
    }

    pub fn clear_hover(&mut self) {
        self.hovered = None;
    }

    /// Links scroll away under a resting pointer, the top bar does not.
    pub(super) fn clear_link_hover(&mut self) {
        if !matches!(self.hovered, Some(Target::Nav(_))) {
            self.hovered = None;
        }
    }

    /// Handle a pointer press. Returns a URL when the target is external.
    pub fn click(&mut self, x: usize, y: usize) -> Option<&'static str> {
        self.logo_presses = 0;
        if self.help || self.view == View::Lichen {
            self.back();
            return None;
        }
        // A click does not leave the keyboard focus behind: the link would
        // stay lit while the pointer lights another one.
        match self.target_at(x, y)? {
            Target::Logo => {
                self.select_section(0);
                None
            }
            // The rail stays in the page. The section holds the link.
            Target::Nav(item) if self.page().rail => {
                self.select_section(ui::section_of(item)?);
                None
            }
            Target::Nav(NavItem::Section(index)) => {
                self.select_section(index);
                None
            }
            Target::Nav(NavItem::Destination(slot)) => {
                self.focus = None;
                destination_url(slot)
            }
            Target::Link(index) => {
                self.focus = None;
                self.activate_link(index)
            }
        }
    }
}
