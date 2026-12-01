//! The enlarged Unicode specimen.

use ratatui::layout::Rect;
use web_sys::Document;

use super::{Canvas, Viewport};
use crate::app::FontStatus;
use crate::ui;
use crate::visuals::Unicode;

/// The enlarged Unicode specimen, measured and centred in its cell area.
pub struct GlyphSurface {
    canvas: Option<Canvas>,
    painted: Option<Painted>,
}

/// The content of the last painted frame. The browser does not repaint an
/// unchanged frame.
type Painted = (char, u32, u32, u16, u16, FontStatus);

/// Largest font size the specimen is magnified to, as a multiple of 100px.
const MAX_MAGNIFICATION: f64 = 15.0;

impl GlyphSurface {
    pub fn new(document: &Document) -> Self {
        let canvas = Canvas::find(document, "unicode-glyph");
        Self {
            canvas,
            painted: None,
        }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some(canvas) = &self.canvas {
            canvas.set_visible(visible);
        }
    }

    /// Draw the specimen as large as the glyph area allows.
    pub fn paint(&mut self, unicode: &Unicode, status: FontStatus, area: Rect, viewport: Viewport) {
        let Some(canvas) = &self.canvas else {
            return;
        };
        let (element, context) = (&canvas.element, &canvas.context);
        let glyph = unicode.glyph();
        let painted = (
            glyph,
            viewport.width as u32,
            viewport.height as u32,
            area.width,
            area.height,
            status,
        );
        if self.painted == Some(painted) {
            return;
        }
        self.painted = Some(painted);

        element.set_width(viewport.width as u32);
        element.set_height(viewport.height as u32);
        canvas.set_css_size(viewport.width, viewport.height);
        context.clear_rect(0.0, 0.0, viewport.width, viewport.height);
        if status != FontStatus::Ready {
            return;
        }

        let family = unicode.font_family();
        let text = glyph.to_string();
        let (cell_width, cell_height) = viewport.cell(area);
        let layout = ui::unicode_layout(unicode, area.width as usize, area.height as usize);
        let left = layout.glyph_x as f64 * cell_width;
        let top = layout.glyph_y as f64 * cell_height;
        let width = (layout.glyph_width as f64 * cell_width).max(1.0);
        let height = (layout.glyph_height as f64 * cell_height).max(1.0);

        context.set_text_baseline("alphabetic");
        context.set_font(&format!("100px '{family}'"));
        let Ok(metrics) = context.measure_text(&text) else {
            return;
        };
        let ink_width =
            (metrics.actual_bounding_box_left() + metrics.actual_bounding_box_right()).max(1.0);
        let ink_height =
            (metrics.actual_bounding_box_ascent() + metrics.actual_bounding_box_descent()).max(1.0);
        let scale = (width * 0.88 / ink_width)
            .min(height * 0.88 / ink_height)
            .min(MAX_MAGNIFICATION);
        context.set_font(&format!("{}px '{family}'", 100.0 * scale));
        let Ok(metrics) = context.measure_text(&text) else {
            return;
        };
        let ink_width = metrics.actual_bounding_box_left() + metrics.actual_bounding_box_right();
        let ink_height =
            metrics.actual_bounding_box_ascent() + metrics.actual_bounding_box_descent();
        let x = left + (width - ink_width) / 2.0 + metrics.actual_bounding_box_left();
        let y = top + (height - ink_height) / 2.0 + metrics.actual_bounding_box_ascent();
        context.set_fill_style_str("#eeeeee");
        let _ = context.fill_text(&text, x, y);
    }
}
