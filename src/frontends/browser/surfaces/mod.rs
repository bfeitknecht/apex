//! What the browser paints besides the Ratatui cells: two canvases on top of
//! them and a transparent text layer.

mod fonts;
mod glyph;
mod lichen;
mod mirror;
mod viewport;

use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Document, HtmlCanvasElement};

pub use fonts::FontCache;
pub use glyph::GlyphSurface;
pub use lichen::LichenSurface;
pub use mirror::TextMirror;
pub use viewport::{set_cell_size, Viewport};

/// A canvas of the page and its 2D context.
struct Canvas {
    element: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
}

impl Canvas {
    fn find(document: &Document, id: &str) -> Option<Self> {
        let element = document.get_element_by_id(id)?;
        let element = element.dyn_into::<HtmlCanvasElement>().ok()?;
        let context = element.get_context("2d").ok()??;
        let context = context.dyn_into().ok()?;
        Some(Self { element, context })
    }

    fn set_visible(&self, visible: bool) {
        self.set_style("display", if visible { "block" } else { "none" });
    }

    /// Size on the page, in CSS pixels.
    fn set_css_size(&self, width: f64, height: f64) {
        self.set_style("width", &format!("{width}px"));
        self.set_style("height", &format!("{height}px"));
    }

    fn set_style(&self, property: &str, value: &str) {
        let _ = self.element.style().set_property(property, value);
    }
}
