//! The colony as square pixels.

use wasm_bindgen::Clamped;
use web_sys::{Document, ImageData};

use super::Canvas;
use crate::visuals::Lichen;

/// The colony drawn as square pixels.
pub struct LichenSurface {
    canvas: Option<Canvas>,
}

impl LichenSurface {
    pub fn new(document: &Document) -> Self {
        let canvas = Canvas::find(document, "lichen-pixels");
        Self { canvas }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some(canvas) = &self.canvas {
            canvas.set_visible(visible);
        }
    }

    /// Paint one frame, downsampled by the display pixelation.
    pub fn paint(&self, lichen: &Lichen, columns: usize, rows: usize, cell_size: usize) {
        let Some(canvas) = &self.canvas else {
            return;
        };
        let (element, context) = (&canvas.element, &canvas.context);
        if lichen.size() != (columns, rows) {
            return;
        }
        let factor = 1usize << lichen.pixelation();
        let out_columns = columns.div_ceil(factor);
        let out_rows = rows.div_ceil(factor);
        let pixel_size = cell_size * factor;
        if element.width() != out_columns as u32 || element.height() != out_rows as u32 {
            element.set_width(out_columns as u32);
            element.set_height(out_rows as u32);
        }
        canvas.set_css_size(
            (out_columns * pixel_size) as f64,
            (out_rows * pixel_size) as f64,
        );

        let rgba: Vec<u8> = lichen
            .pooled()
            .into_iter()
            .flat_map(|level| [level, level, level, 255])
            .collect();
        if let Ok(image) = ImageData::new_with_u8_clamped_array_and_sh(
            Clamped(&rgba),
            out_columns as u32,
            out_rows as u32,
        ) {
            let _ = context.put_image_data(&image, 0.0, 0.0);
        }
    }
}
