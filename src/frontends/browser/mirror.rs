//! Selectable text behind the painted cells.

use ratatui::buffer::Buffer;
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement};

use super::Metrics;

/// A transparent copy of the cells: selection, copy and find work on it.
pub struct TextMirror {
    layer: Option<HtmlElement>,
    text: String,
    metrics: Option<Metrics>,
}

impl TextMirror {
    pub fn new(document: &Document) -> Self {
        let layer = document
            .get_element_by_id("selectable-text")
            .and_then(|element| element.dyn_into::<HtmlElement>().ok());
        Self {
            layer,
            text: String::new(),
            metrics: None,
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some(layer) = &self.layer {
            let display = if visible { "block" } else { "none" };
            let _ = layer.style().set_property("display", display);
        }
    }

    /// Copy `buffer` and align its body rows, which move up by `offset` pixels.
    pub fn sync(&mut self, buffer: &Buffer, offset: f64, metrics: Metrics) {
        let Some(layer) = &self.layer else {
            return;
        };
        let area = buffer.area;
        let _ = layer.style().set_property("top", &format!("{}px", -offset));
        let mut text = String::with_capacity((area.width as usize + 1) * area.height as usize);
        for y in 0..area.height {
            if y > 0 {
                text.push('\n');
            }
            for x in 0..area.width {
                text.push_str(buffer[(area.x + x, area.y + y)].symbol());
            }
        }
        if text != self.text {
            layer.set_text_content(Some(&text));
            self.text = text;
        }
        if self.metrics != Some(metrics) {
            let style = layer.style();
            let (width, height) = (metrics.width, metrics.height);
            let _ = style.set_property("--cell-width", &format!("{width}px"));
            let _ = style.set_property("--cell-height", &format!("{height}px"));
            let _ = style.set_property("font-size", &format!("{}px", metrics.font));
            let _ = style.set_property("line-height", &format!("{height}px"));
            let _ = style.set_property("letter-spacing", &format!("calc({width}px - 1ch)"));
            self.metrics = Some(metrics);
        }
    }
}
