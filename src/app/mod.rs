//! Application state: the current view, scrolling, focus and animation.
//!
//! An [`App`] knows nothing about terminals or pixels. A frontend decodes its
//! input into [`Command`]s and pointer calls, calls [`App::tick`] once per
//! frame and draws with [`crate::ui::draw`].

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

/// Screens the application can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The portfolio, with the index of the section in view.
    Portfolio(usize),
    /// The hidden lichen colony: Enter three times on the logo.
    Lichen,
    /// A footer document, read inside the terminal.
    Document(Document),
}

pub struct App {
    pub view: View,
    pub width: usize,
    pub height: usize,
    pub help: bool,

    pub scroll_offset: usize,
    pub document_scroll: usize,

    pub focus: Option<Focus>,
    pub hovered: Option<Target>,
    /// Enter presses on the focused logo in a row.
    logo_presses: u8,
    pending_g: bool,

    pub lichen: Lichen,
    seed: fn() -> u64,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

/// A seed from the wall clock (and the browser's random source).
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
        Self::with_seed(seed)
    }

    /// An app whose colony draws its seeds from `seed`.
    pub fn with_seed(seed: fn() -> u64) -> Self {
        Self {
            view: View::Portfolio(0),
            width: 80,
            height: 24,
            help: false,
            scroll_offset: 0,
            document_scroll: 0,
            focus: None,
            hovered: None,
            logo_presses: 0,
            pending_g: false,
            lichen: Lichen::new(seed()),
            seed,
        }
    }

    /// Record the terminal size and keep the scroll position valid.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width as usize;
        self.height = height as usize;
        match self.view {
            View::Portfolio(_) => self.set_scroll(self.scroll_offset),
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

    fn page(&self) -> ui::PortfolioPage {
        ui::portfolio_page(self.width, self.height)
    }

    fn document_max_scroll(&self, document: Document) -> usize {
        ui::document_max_scroll(document, self.width, self.height)
    }

    /// Index of the section in view, or `section_count()` in the colony.
    pub fn nav_index(&self) -> usize {
        match self.view {
            View::Portfolio(index) => index,
            View::Document(_) => self.page().active(self.scroll_offset),
            View::Lichen => ui::section_count(),
        }
    }

    /// Scroll the portfolio to `requested`, clamped to the page.
    fn set_scroll(&mut self, requested: usize) {
        let page = self.page();
        self.scroll_offset = requested.min(page.max_scroll());
        self.view = View::Portfolio(page.active(self.scroll_offset));
    }

    /// Jump to a portfolio section.
    pub fn select_section(&mut self, index: usize) {
        self.help = false;
        self.pending_g = false;
        self.focus = None;
        self.clear_link_hover();
        if let Some(&offset) = self.page().offsets.get(index) {
            self.set_scroll(offset);
        }
    }

    /// Left and right: the previous or next section.
    pub fn change_section(&mut self, delta: i32) {
        self.clear_hover();
        self.select_section(shift(self.nav_index(), delta, ui::section_count() - 1));
    }

    /// Up and down: scroll, or zoom the colony.
    pub fn navigate(&mut self, delta: i32) {
        if self.help {
            return;
        }
        match self.view {
            View::Portfolio(_) => {
                self.unfocus_link();
                self.clear_link_hover();
                self.set_scroll(shift(self.scroll_offset, delta, self.page().max_scroll()));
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
            self.set_scroll(self.scroll_offset);
        }
    }
}

/// `value + delta`, clamped to `0..=max`.
fn shift(value: usize, delta: i32, max: usize) -> usize {
    (value as i64 + delta as i64).clamp(0, max as i64) as usize
}
