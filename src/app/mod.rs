//! Application state: the current view, scrolling, focus and animation.
//!
//! An [`App`] knows nothing about terminals or pixels. A frontend decodes its
//! input into [`Command`]s and pointer calls, calls [`App::tick`] once per
//! frame and draws with [`crate::ui::draw`].

mod clock;
mod focus;
mod input;
mod pointer;

#[cfg(test)]
mod tests;

use crate::ui;
use crate::visuals::{Crash, Fractal, Lichen, Unicode, Visual, VISUALS};
use clock::TapCounter;

pub use crate::content::Document;
pub use focus::Focus;
pub use input::Command;
pub use pointer::Target;

/// Screens the application can show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    /// The portfolio, with the index of the section in view.
    Portfolio(usize),
    /// The hidden menu that lists the visuals.
    Visuals,
    Unicode,
    Lichen,
    Fractal,
    Crash,
    /// A footer document, read inside the terminal.
    Document(Document),
}

impl View {
    /// Whether this view draws a [`crate::visuals`] visual.
    pub fn is_visual(self) -> bool {
        matches!(
            self,
            Self::Unicode | Self::Lichen | Self::Fractal | Self::Crash
        )
    }
}

/// How far the browser has got with loading the specimen's font.
#[cfg(target_arch = "wasm32")]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FontStatus {
    #[default]
    NotRequested,
    Loading,
    Ready,
    Failed,
}

pub struct App {
    pub view: View,
    pub width: usize,
    pub height: usize,
    pub help: bool,

    pub scroll_offset: usize,
    pub document_scroll: usize,
    /// Index into `VISUALS`, the highlighted entry of the hidden menu.
    pub menu: usize,
    /// Section to return to from the hidden menu.
    previous: usize,

    pub focus: Option<Focus>,
    pub hovered: Option<Target>,
    logo: TapCounter,
    pending_g: bool,

    pub lichen: Lichen,
    pub fractal: Fractal,
    pub crash: Crash,
    /// Built on first use: parsing the catalogue takes a few milliseconds.
    pub unicode: Option<Unicode>,
    #[cfg(target_arch = "wasm32")]
    pub unicode_font_status: FontStatus,
    seed: fn() -> u64,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        Self::with_seed(clock::seed)
    }

    /// An app whose visuals draw their seeds from `seed`.
    pub fn with_seed(seed: fn() -> u64) -> Self {
        Self {
            view: View::Portfolio(0),
            width: 80,
            height: 24,
            help: false,
            scroll_offset: 0,
            document_scroll: 0,
            menu: 0,
            previous: 0,
            focus: None,
            hovered: None,
            logo: TapCounter::default(),
            pending_g: false,
            lichen: Lichen::new(seed()),
            fractal: Fractal::new(),
            crash: Crash::new(),
            unicode: None,
            #[cfg(target_arch = "wasm32")]
            unicode_font_status: FontStatus::NotRequested,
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
            _ => {}
        }
    }

    /// Advance the visual in view. Returns `true` when a new frame is due.
    pub fn tick(&mut self, elapsed_ms: u64) -> bool {
        if self.view != View::Lichen {
            self.lichen.pacer.reset_clock();
        }
        if self.view != View::Fractal || self.help {
            self.fractal.reset_clock();
        }
        match self.view {
            View::Lichen => self.lichen.advance(elapsed_ms),
            View::Fractal if !self.help => self.fractal.advance(elapsed_ms),
            View::Crash if !self.help => self.crash.advance(elapsed_ms),
            _ => false,
        }
    }

    fn page(&self) -> ui::PortfolioPage {
        ui::portfolio_page(self.width, self.height)
    }

    fn document_max_scroll(&self, document: Document) -> usize {
        ui::document_max_scroll(document, self.width, self.height)
    }

    /// Index of the section in view, or `section_count()` in the menu and the visuals.
    pub fn nav_index(&self) -> usize {
        match self.view {
            View::Portfolio(index) => index,
            View::Document(_) => self.page().active(self.scroll_offset),
            _ => ui::section_count(),
        }
    }

    /// Scroll the portfolio to `requested`, clamped to the page.
    fn set_scroll(&mut self, requested: usize) {
        let page = self.page();
        self.scroll_offset = requested.min(page.max_scroll());
        self.view = View::Portfolio(page.active(self.scroll_offset));
    }

    /// Jump to a portfolio section, or open the hidden menu for `section_count()`.
    pub fn select_section(&mut self, index: usize) {
        self.help = false;
        self.pending_g = false;
        self.focus = None;
        self.clear_link_hover();
        if index < ui::section_count() {
            self.set_scroll(self.page().offsets[index]);
            return;
        }
        if let View::Portfolio(section) = self.view {
            self.previous = section;
        }
        self.view = View::Visuals;
        self.menu = 0;
    }

    /// Left and right: the previous or next section, menu entry or pan.
    pub fn change_section(&mut self, delta: i32) {
        self.clear_hover();
        match self.view {
            View::Fractal => self.fractal.pan(delta as f64, 0.0),
            View::Visuals => self.move_menu(delta),
            _ => self.select_section(shift(self.nav_index(), delta, ui::section_count() - 1)),
        }
    }

    /// Up and down: scroll or move within the current view.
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
            View::Visuals => self.move_menu(delta),
            View::Lichen => self.lichen.pixelate(delta),
            View::Fractal => self.fractal.pan(0.0, delta as f64),
            View::Unicode => {
                if let Some(unicode) = self.unicode.as_mut() {
                    unicode.walk(delta);
                }
            }
            View::Crash => {}
        }
    }

    fn move_menu(&mut self, delta: i32) {
        self.menu = shift(self.menu, delta, VISUALS.len() - 1);
    }

    /// Open a visual from the hidden menu.
    pub fn open(&mut self, visual: Visual) {
        self.help = false;
        self.clear_hover();
        self.view = match visual {
            Visual::Unicode => {
                self.unicode
                    .get_or_insert_with(|| Unicode::new((self.seed)()));
                View::Unicode
            }
            Visual::Lichen => View::Lichen,
            Visual::Fractal => View::Fractal,
            Visual::Crash => View::Crash,
        };
    }

    /// Close the help, or leave a visual, the menu or a document.
    pub fn back(&mut self) {
        if self.help {
            self.help = false;
            return;
        }
        match self.view {
            View::Visuals => self.view = View::Portfolio(self.previous),
            View::Document(_) => self.set_scroll(self.scroll_offset),
            View::Portfolio(_) => {}
            _ => self.view = View::Visuals,
        }
    }
}

/// `value + delta`, clamped to `0..=max`.
fn shift(value: usize, delta: i32, max: usize) -> usize {
    (value as i64 + delta as i64).clamp(0, max as i64) as usize
}
