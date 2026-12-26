//! The colony as square pixels on its own canvas.

use wasm_bindgen::{Clamped, JsCast};
use web_sys::{CanvasRenderingContext2d, Document, HtmlCanvasElement, ImageData};

use crate::visuals::Lichen;

pub struct LichenSurface {
    canvas: Option<(HtmlCanvasElement, CanvasRenderingContext2d)>,
}

impl LichenSurface {
    pub fn new(document: &Document) -> Self {
        let canvas = document
            .get_element_by_id("lichen-pixels")
            .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
            .and_then(|element| {
                let context = element.get_context("2d").ok()??.dyn_into().ok()?;
                Some((element, context))
            });
        if canvas.is_none() {
            log!("no #lichen-pixels canvas");
        }
        Self { canvas }
    }

    pub fn set_visible(&self, visible: bool) {
        if let Some((canvas, _)) = &self.canvas {
            let display = if visible { "block" } else { "none" };
            let _ = canvas.style().set_property("display", display);
        }
    }

    // Limit the simulation to about 500,000 cells on large displays.
    pub fn resize(&self, lichen: &mut Lichen, (width, height): (f64, f64)) -> usize {
        let cell = (width * height / 500_000.0).sqrt().ceil().max(2.0);
        lichen.resize(
            (width / cell).ceil() as usize,
            (height / cell).ceil() as usize,
        );
        cell as usize
    }

    pub fn paint(&self, lichen: &Lichen, cell: usize) {
        let Some((canvas, context)) = &self.canvas else {
            return;
        };
        let (columns, rows) = lichen.size();
        let factor = 1usize << lichen.pixelation();
        let (width, height) = (columns.div_ceil(factor), rows.div_ceil(factor));
        if canvas.width() != width as u32 || canvas.height() != height as u32 {
            canvas.set_width(width as u32);
            canvas.set_height(height as u32);
        }
        let style = canvas.style();
        let _ = style.set_property("width", &format!("{}px", width * cell * factor));
        let _ = style.set_property("height", &format!("{}px", height * cell * factor));
        let rgba: Vec<u8> = lichen
            .pooled()
            .into_iter()
            .flat_map(|level| [level, level, level, 255])
            .collect();
        match ImageData::new_with_u8_clamped_array_and_sh(
            Clamped(&rgba),
            width as u32,
            height as u32,
        ) {
            Ok(image) => {
                let _ = context.put_image_data(&image, 0.0, 0.0);
            }
            Err(error) => log!("colony frame: {error:?}"),
        }
    }
}
