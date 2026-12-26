use ratatui::buffer::Buffer;
use ratatui::style::Color;

use crate::visuals::Lichen;

/// The colony as half blocks: two vertically stacked pixels per character cell.
pub(super) fn draw_lichen(buffer: &mut Buffer, lichen: &Lichen) {
    let area = buffer.area;
    let (width, height) = (area.width as usize, area.height as usize);
    let (grid_width, grid_height) = lichen.size();
    let factor = 1usize << lichen.pixelation();

    let pooled = lichen.pooled();
    let pooled_width = grid_width.div_ceil(factor);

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
