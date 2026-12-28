mod focus;
mod input;
mod pointer;

#[cfg(test)]
mod tests;

use crate::ui;
use crate::visuals::Lichen;

pub use crate::content::Document;
pub use focus::Focus;
pub use input::Command;
pub use pointer::Target;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The portfolio, with the index of the section in view.
    Portfolio(usize),
    Lichen,
    Document(Document),
}

pub struct App {
    pub view: View,
    width: usize,
    height: usize,
    /// A touch screen shows the rail at every width.
    touch: bool,
    page: ui::PortfolioPage,
    pub help: bool,

    pub scroll_offset: usize,
    pub document_scroll: usize,

    pub focus: Option<Focus>,
    pub hovered: Option<Target>,
    /// Enter presses on the focused logo in a row.
    logo_presses: u8,
    pending_g: bool,

    pub lichen: Lichen,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

fn seed() -> u64 {
    #[cfg(target_arch = "wasm32")]
    {
        (js_sys::Date::now() as u64) ^ ((js_sys::Math::random() * u32::MAX as f64) as u64)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(41, |elapsed| elapsed.as_nanos() as u64)
    }
}

impl App {
    pub fn new() -> Self {
        let (width, height) = (80, 24);
        Self {
            view: View::Portfolio(0),
            width,
            height,
            touch: false,
            page: ui::portfolio_page(width, height, false),
            help: false,
            scroll_offset: 0,
            document_scroll: 0,
            focus: None,
            hovered: None,
            logo_presses: 0,
            pending_g: false,
            lichen: Lichen::new(seed()),
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        let (width, height) = (width as usize, height as usize);
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.lay_out();
    }

    pub fn set_touch(&mut self, touch: bool) {
        if touch != self.touch {
            self.touch = touch;
            self.lay_out();
        }
    }

    fn lay_out(&mut self) {
        let rail = self.touch || !ui::bar_fits(self.width);
        // Wrapping can change the number of rows that belong to one link.
        let page = ui::portfolio_page(self.width, self.height, rail);
        if let Some(Focus::Link(index)) = self.focus {
            self.focus = self
                .page
                .links
                .get(index)
                .and_then(|old| page.links.iter().position(|link| link.target == old.target))
                .map(Focus::Link);
        }
        self.page = page;
        self.clear_hover();
        match self.view {
            View::Portfolio(_) => self.restore_portfolio(),
            View::Document(document) => {
                let max = self.document_max_scroll(document);
                self.document_scroll = self.document_scroll.min(max);
            }
            View::Lichen => {}
        }
    }

    /// Advance the colony when it is in view. Returns `true` when a new frame is due.
    pub fn tick(&mut self, elapsed_ms: u64) -> bool {
        if self.view != View::Lichen {
            self.lichen.pacer.reset_clock();
            return false;
        }
        self.lichen.advance(elapsed_ms)
    }

    pub(crate) fn page(&self) -> &ui::PortfolioPage {
        &self.page
    }

    fn document_max_scroll(&self, document: Document) -> usize {
        ui::document_max_scroll(document, self.width, self.height)
    }

    /// Index of the section in view, or `section_count()` in the colony.
    pub fn nav_index(&self) -> usize {
        match self.view {
            View::Portfolio(index) => index,
            View::Document(_) => self.page.active(self.scroll_offset),
            View::Lichen => ui::section_count(),
        }
    }

    fn set_scroll(&mut self, requested: usize) {
        self.scroll_offset = requested.min(self.page.max_scroll());
        self.view = View::Portfolio(self.page.active(self.scroll_offset));
    }

    fn restore_portfolio(&mut self) {
        self.set_scroll(self.scroll_offset);
        if let Some(Focus::Link(index)) = self.focus {
            self.reveal(self.page.links[index].row);
        }
    }

    pub fn select_section(&mut self, index: usize) {
        self.help = false;
        self.pending_g = false;
        self.focus = None;
        self.clear_link_hover();
        if let Some(&offset) = self.page.offsets.get(index) {
            self.set_scroll(offset);
        }
    }

    pub fn change_section(&mut self, delta: i32) {
        self.clear_hover();
        self.select_section(shift(self.nav_index(), delta, ui::section_count() - 1));
    }

    pub fn navigate(&mut self, delta: i32) {
        if self.help {
            return;
        }
        match self.view {
            View::Portfolio(_) => {
                self.unfocus_link();
                self.clear_link_hover();
                self.set_scroll(self.scroll_offset.saturating_add_signed(delta as isize));
            }
            View::Document(document) => {
                let max = self.document_max_scroll(document);
                self.document_scroll = shift(self.document_scroll, delta, max);
            }
            View::Lichen => self.lichen.pixelate(delta),
        }
    }

    /// Close the help, or go back to the portfolio where it was.
    pub fn back(&mut self) {
        if self.help {
            self.help = false;
        } else if !matches!(self.view, View::Portfolio(_)) {
            self.clear_hover();
            self.restore_portfolio();
        }
    }
}

fn shift(value: usize, delta: i32, max: usize) -> usize {
    value.saturating_add_signed(delta as isize).min(max)
}
