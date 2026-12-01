//! Selectable text over the rendered cells.

use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement};

use super::Viewport;

/// A transparent copy of the rendered cells for native text selection.
pub struct TextMirror {
    layer: Option<HtmlElement>,
    text: String,
}

impl TextMirror {
    pub fn new(document: &Document) -> Self {
        let layer = document
            .get_element_by_id("selectable-text")
            .and_then(|element| element.dyn_into::<HtmlElement>().ok());
        Self {
            layer,
            text: String::new(),
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some(layer) = self.layer.as_ref() {
            let _ = layer
                .style()
                .set_property("display", if visible { "block" } else { "none" });
        }
    }

    /// Copy the cells into the layer and align it with the rendered grid.
    pub fn sync(&mut self, frame: &mut ratatui::Frame, viewport: Viewport) {
        let Some(layer) = self.layer.as_ref() else {
            return;
        };
        let area = frame.area();
        let mut text = String::with_capacity(
            area.width as usize * area.height as usize + area.height as usize,
        );
        let buffer = frame.buffer_mut();
        for y in 0..area.height {
            for x in 0..area.width {
                text.push_str(buffer[(area.x + x, area.y + y)].symbol());
            }
            if y + 1 < area.height {
                text.push('\n');
            }
        }
        if text != self.text {
            layer.set_text_content(Some(&text));
            self.text = text;
        }
        let (cell_width, cell_height) = viewport.cell(area);
        let _ = layer
            .style()
            .set_property("--cell-width", &format!("{cell_width}px"));
        let _ = layer
            .style()
            .set_property("--cell-height", &format!("{cell_height}px"));
        let _ = layer
            .style()
            .set_property("line-height", &format!("{cell_height}px"));
        let _ = layer
            .style()
            .set_property("letter-spacing", &format!("calc({cell_width}px - 1ch)"));
    }
}
