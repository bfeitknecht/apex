//! Cells of the animated visuals.

use ratatui::style::Color;
use ratatui::Frame;

use super::theme::{put, MUTED};
use crate::visuals::crash::PALETTE;
use crate::visuals::{Crash, Fractal, Lichen};

/// The Crash sweep: one CP437 character per cell, sixteen EGA colours.
pub(super) fn draw_crash(frame: &mut Frame, crash: &Crash) {
    let area = frame.area();
    let (width, height) = (area.width as usize, area.height as usize);
    let colour = |index: u8| {
        let (r, g, b) = PALETTE[index as usize];
        Color::Rgb(r, g, b)
    };
    let buffer = frame.buffer_mut();
    for y in 0..height {
        for x in 0..width {
            let (glyph, foreground, background) = crash.cell(x, y);
            buffer[(area.x + x as u16, area.y + y as u16)]
                .set_char(glyph)
                .set_fg(colour(foreground))
                .set_bg(colour(background));
        }
    }
}

/// The quaternion Julia explorer, one character per cell.
pub(super) fn draw_fractal(frame: &mut Frame, fractal: &Fractal) {
    let area = frame.area();
    let width = area.width as usize;
    for (row, line) in fractal.rows(width, area.height as usize).iter().enumerate() {
        put(frame, 0, row, line, MUTED);
    }
}

/// The colony as half blocks: two vertically stacked pixels per character cell.
pub(super) fn draw_lichen(frame: &mut Frame, lichen: &Lichen) {
    let area = frame.area();
    let (width, height) = (area.width as usize, area.height as usize);
    let (grid_width, grid_height) = lichen.size();
    let factor = 1usize << lichen.pixelation();

    let pooled = lichen.pooled();
    let pooled_width = grid_width.div_ceil(factor);

    let buffer = frame.buffer_mut();
    for y in 0..height {
        for x in 0..width {
            let column = (x * grid_width / width.max(1)) / factor;
            let top = ((y * 2) * grid_height / (height * 2).max(1)) / factor;
            let bottom = ((y * 2 + 1) * grid_height / (height * 2).max(1)) / factor;
            let grey = |index: usize| {
                let level = pooled[index];
                Color::Rgb(level, level, level)
            };
            buffer[(area.x + x as u16, area.y + y as u16)]
                .set_char('▀')
                .set_fg(grey(top * pooled_width + column))
                .set_bg(grey(bottom * pooled_width + column));
        }
    }
}
