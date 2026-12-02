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
    /// Index into `VISUALS`.
    MenuEntry(usize),
}

impl App {
    fn target_at(&self, x: usize, y: usize) -> Option<Target> {
        match self.view {
            View::Visuals => ui::visual_ranges(self.width, self.height)
                .iter()
                .position(|&(start, row, len)| y == row && (start..start + len).contains(&x))
                .map(Target::MenuEntry),
            View::Portfolio(_) if y == ui::LOGO_ROW && ui::LOGO_COLUMNS.contains(&x) => {
                Some(Target::Logo)
            }
            View::Portfolio(_) | View::Document(_) if y < ui::HEADER_ROWS => {
                ui::nav_item_at(self.width, x).map(Target::Nav)
            }
            View::Portfolio(_) => self
                .page()
                .link_at(self.scroll_offset, x, y)
                .map(Target::Link),
            _ => None,
        }
    }

    /// Update the hover state. Returns `true` over something clickable.
    pub fn hover(&mut self, x: usize, y: usize) -> bool {
        let active = !self.help && matches!(self.view, View::Portfolio(_) | View::Visuals);
        let target = self.target_at(x, y).filter(|_| active);
        self.hovered = target;
        target.is_some()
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
        let target = self.target_at(x, y);
        if target != Some(Target::Logo) {
            self.logo.reset();
        }
        if self.help {
            self.help = false;
            return None;
        }
        if self.view.is_visual() {
            self.back();
            return None;
        }
        match target? {
            Target::Logo => {
                self.activate_logo();
                None
            }
            Target::MenuEntry(index) => {
                self.menu = index;
                self.activate()
            }
            Target::Nav(NavItem::Section(index)) => {
                self.select_section(index);
                None
            }
            // A click does not leave the keyboard focus behind: the link
            // would stay lit while the pointer lights another one.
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
