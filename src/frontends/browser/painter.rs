//! Paints a Ratatui buffer on a Canvas 2D: one glyph per cell.
//!
//! Colours and styles follow the old WebGL renderer: `Reset` is white on
//! black, `REVERSED` swaps the two, and the underline lies at 0.9 of the cell.
//! The light scheme inverts every colour here, except in the cells of the
//! logo (`PAPER`). A CSS filter would do the
//! same, but WebKit can draw a filtered canvas at a lower resolution.

use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier};
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, HtmlCanvasElement};

use crate::ui::PAPER;

/// The font of the grid, in the syntax of `FontFaceSet.load`.
pub const FONT: &str = "16px \"Commit Mono\"";

/// The font size in CSS pixels at zoom 1.
pub const BASE_FONT: f64 = 16.0;

/// The font of the grid at `size` CSS pixels, in the syntax of `context.font`.
fn family(size: f64) -> String {
    format!("{size}px \"Commit Mono\", monospace")
}

/// The size of one cell in CSS pixels, snapped to device pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub width: f64,
    pub height: f64,
    /// From the top of the cell to the baseline.
    ascent: f64,
    /// The device pixel ratio of the measurement.
    pub ratio: f64,
    /// The font size of the measurement, in CSS pixels.
    pub font: f64,
}

impl Metrics {
    /// Round `pixels` to whole device pixels.
    pub fn snap(self, pixels: f64) -> f64 {
        (pixels * self.ratio).round() / self.ratio
    }

    /// The columns and rows that fit the viewport.
    pub fn grid(self, (width, height): (f64, f64)) -> (u16, u16) {
        let count = |pixels: f64, cell: f64| ((pixels / cell) as u16).max(1);
        (count(width, self.width), count(height, self.height))
    }
}

/// The device pixel ratio. Browser zoom below 100 % makes it less than 1.
pub fn ratio() -> f64 {
    web_sys::window()
        .map(|window| window.device_pixel_ratio())
        .filter(|ratio| *ratio > 0.0)
        .unwrap_or(1.0)
}

pub struct Painter {
    canvas: HtmlCanvasElement,
    context: CanvasRenderingContext2d,
    metrics: Metrics,
    /// What the canvas shows now. An equal frame is not painted again.
    painted: Option<(Buffer, f64, bool, bool)>,
}

impl Painter {
    pub fn new(canvas: HtmlCanvasElement, font: f64) -> Option<Self> {
        let context: CanvasRenderingContext2d = canvas.get_context("2d").ok()??.dyn_into().ok()?;
        let metrics = measure(&context, font);
        Some(Self {
            canvas,
            context,
            metrics,
            painted: None,
        })
    }

    pub fn metrics(&self) -> Metrics {
        self.metrics
    }

    /// Measure the cell again, for the current device pixel ratio and `font`.
    pub fn measure(&mut self, font: f64) {
        self.metrics = measure(&self.context, font);
        self.painted = None;
    }

    /// Paint `buffer` over the viewport. Rows from `split` on move up by
    /// `offset` pixels. `blank` paints only the background. `light` inverts
    /// the colours.
    pub fn paint(
        &mut self,
        buffer: &Buffer,
        viewport: (f64, f64),
        split: u16,
        offset: f64,
        blank: bool,
        light: bool,
    ) {
        let ratio = ratio();
        let (width, height) = (
            (viewport.0 * ratio).round() as u32,
            (viewport.1 * ratio).round() as u32,
        );
        if self.canvas.width() != width
            || self.canvas.height() != height
            || ratio != self.metrics.ratio
        {
            // A new size clears the canvas and its state.
            self.canvas.set_width(width);
            self.canvas.set_height(height);
            let style = self.canvas.style();
            // Exactly one canvas pixel per device pixel, or the browser scales it.
            let _ = style.set_property("width", &format!("{}px", width as f64 / ratio));
            let _ = style.set_property("height", &format!("{}px", height as f64 / ratio));
            self.painted = None;
        }
        if self
            .painted
            .as_ref()
            .is_some_and(|(last, last_offset, last_blank, last_light)| {
                last == buffer
                    && *last_offset == offset
                    && *last_blank == blank
                    && *last_light == light
            })
        {
            return;
        }

        let context = &self.context;
        let cell = self.metrics.height;
        let _ = context.set_transform(ratio, 0.0, 0.0, ratio, 0.0, 0.0);
        context.set_text_baseline("alphabetic");
        let mut pen = Pen {
            invert: if light { WHITE } else { BLACK },
            ..Pen::default()
        };
        pen.fill(context, BLACK);
        context.fill_rect(0.0, 0.0, viewport.0, viewport.1);
        if !blank {
            for row in split..buffer.area.height {
                self.row(&mut pen, buffer, row, row as f64 * cell - offset);
            }
            // The header covers the body rows that move under it.
            let top = f64::from(split.min(buffer.area.height)) * cell;
            pen.fill(context, BLACK);
            context.fill_rect(0.0, 0.0, viewport.0, top);
            for row in 0..split.min(buffer.area.height) {
                self.row(&mut pen, buffer, row, row as f64 * cell);
            }
        }
        self.painted = Some((buffer.clone(), offset, blank, light));
    }

    fn row(&self, pen: &mut Pen, buffer: &Buffer, row: u16, top: f64) {
        let Metrics {
            width,
            height,
            ascent,
            ratio,
            font,
        } = self.metrics;
        let context = &self.context;
        for column in 0..buffer.area.width {
            let cell = &buffer[(buffer.area.x + column, buffer.area.y + row)];
            let (mut foreground, mut background) = (rgb(cell.fg, WHITE), rgb(cell.bg, BLACK));
            if cell.modifier.contains(Modifier::REVERSED) {
                std::mem::swap(&mut foreground, &mut background);
            }
            // The logo keeps its colours: undo the inversion of the pen.
            if cell.fg == PAPER || cell.bg == PAPER {
                foreground ^= pen.invert;
                background ^= pen.invert;
            }
            let left = column as f64 * width;
            if background != BLACK {
                pen.fill(context, background);
                context.fill_rect(left, top, width, height);
            }
            let symbol = cell.symbol();
            let underline = cell.modifier.contains(Modifier::UNDERLINED);
            if symbol.trim().is_empty() && !underline {
                continue;
            }
            pen.fill(context, foreground);
            if !symbol.trim().is_empty() {
                pen.font(context, cell.modifier, font);
                let _ = context.fill_text(symbol, left, top + ascent);
            }
            if underline {
                let thickness = (height * 0.05).max(1.0 / ratio);
                context.fill_rect(left, top + height * 0.9, width, thickness);
            }
        }
    }
}

const WHITE: u32 = 0xffffff;
const BLACK: u32 = 0x000000;

/// The canvas state of the last cell, so that equal cells set nothing.
#[derive(Default)]
struct Pen {
    fill: Option<u32>,
    font: Option<Modifier>,
    /// XOR mask: white in the light scheme.
    invert: u32,
}

impl Pen {
    fn fill(&mut self, context: &CanvasRenderingContext2d, rgb: u32) {
        let rgb = rgb ^ self.invert;
        if self.fill != Some(rgb) {
            context.set_fill_style_str(&format!("#{rgb:06x}"));
            self.fill = Some(rgb);
        }
    }

    fn font(&mut self, context: &CanvasRenderingContext2d, modifier: Modifier, size: f64) {
        let modifier = modifier & (Modifier::BOLD | Modifier::ITALIC);
        if self.font != Some(modifier) {
            let italic = if modifier.contains(Modifier::ITALIC) {
                "italic "
            } else {
                ""
            };
            let bold = if modifier.contains(Modifier::BOLD) {
                "bold "
            } else {
                ""
            };
            context.set_font(&format!("{italic}{bold}{}", family(size)));
            self.font = Some(modifier);
        }
    }
}

/// The colours of the old renderer. The interface uses only RGB, black and
/// reset; the named colours keep their usual values.
fn rgb(color: Color, reset: u32) -> u32 {
    match color {
        Color::Reset => reset,
        Color::Rgb(r, g, b) => u32::from_be_bytes([0, r, g, b]),
        Color::Black => 0x000000,
        Color::Red => 0x800000,
        Color::Green => 0x008000,
        Color::Yellow => 0x808000,
        Color::Blue => 0x000080,
        Color::Magenta => 0x800080,
        Color::Cyan => 0x008080,
        Color::Gray => 0xc0c0c0,
        Color::DarkGray => 0x808080,
        Color::LightRed => 0xff0000,
        Color::LightGreen => 0x00ff00,
        Color::LightYellow => 0xffff00,
        Color::LightBlue => 0x0000ff,
        Color::LightMagenta => 0xff00ff,
        Color::LightCyan => 0x00ffff,
        Color::White => 0xffffff,
        Color::Indexed(_) => reset,
    }
}

/// The cell is the pixel box of a drawn `█`, as in the old renderer: text
/// metrics include the line gap, so the rows would part.
fn measure(context: &CanvasRenderingContext2d, font: f64) -> Metrics {
    let ratio = ratio();
    let scale = font / BASE_FONT;
    let fallback = Metrics {
        width: 10.0 * scale,
        height: 17.0 * scale,
        ascent: 14.0 * scale,
        ratio,
        font,
    };
    let Some(scratch) = web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.create_element("canvas").ok())
        .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
    else {
        return fallback;
    };
    // Device pixels, with room around the glyph.
    let size = (4.0 * font * ratio).ceil() as u32;
    let origin = (font * ratio).round();
    scratch.set_width(size);
    scratch.set_height(size);
    let Some(pixels) = scratch
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|context| context.dyn_into::<CanvasRenderingContext2d>().ok())
        .and_then(|scratch| {
            scratch.set_font(&family(font * ratio));
            scratch.set_fill_style_str("#fff");
            scratch.fill_text("\u{2588}", origin, origin).ok()?;
            let image = scratch
                .get_image_data(0.0, 0.0, size as f64, size as f64)
                .ok()?;
            Some(image.data().0)
        })
    else {
        return fallback;
    };
    let size = size as usize;
    let (mut left, mut right, mut top, mut bottom) = (size, 0, size, 0);
    for (index, alpha) in pixels.iter().skip(3).step_by(4).enumerate() {
        if *alpha >= 128 {
            let (x, y) = (index % size, index / size);
            (left, right, top, bottom) = (left.min(x), right.max(x), top.min(y), bottom.max(y));
        }
    }
    if right < left || bottom < top {
        return fallback;
    }
    context.set_font(&family(font));
    Metrics {
        width: (right - left + 1) as f64 / ratio,
        height: (bottom - top + 1) as f64 / ratio,
        ascent: (origin - top as f64) / ratio,
        ratio,
        font,
    }
}
