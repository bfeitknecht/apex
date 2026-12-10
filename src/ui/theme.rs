//! Monochrome palette and the buffer primitives every screen shares.
//!
//! The palette is small. A terminal supplies its own foreground and background,
//! so only the accent greys are fixed.

use ratatui::style::{Color, Modifier, Style};
use ratatui::Frame;

pub const WHITE: Color = Color::Rgb(235, 235, 235);
pub const MUTED: Color = Color::Rgb(130, 130, 130);
pub const DIM: Color = Color::Rgb(75, 75, 75);
/// The colours of the logo. They are the same in every scheme: the browser
/// does not invert a cell that has `PAPER`.
pub const PAPER: Color = Color::Rgb(255, 255, 255);
pub const INK: Color = Color::Rgb(0, 0, 0);
/// Terminals show the destination of a link; browsers have a status bar.
pub const SHOW_URLS: bool = cfg!(not(target_arch = "wasm32"));

// Terminals supply their own foreground/background, including over SSH. Browsers
// use a dark canvas which CSS adapts to the system color scheme.
pub fn text_style(fg: Color) -> Style {
    #[cfg(target_arch = "wasm32")]
    {
        Style::default().fg(fg).bg(Color::Black)
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        Style::default()
            .fg(if fg == WHITE { Color::Reset } else { fg })
            .bg(Color::Reset)
    }
}
/// Make the `width` cells at `(x, y)` an OSC 8 hyperlink to `url`.
///
/// Call it after the cells are drawn. Ratatui has no hyperlink style, so each
/// run of equally styled cells becomes one sequence in its first cell, with
/// `ForcedWidth` over the run. Trailing blanks and the `\` row markers stay
/// outside the link. The browser opens links on its own and must not get
/// escape bytes.
#[cfg(target_arch = "wasm32")]
pub fn hyperlink(_: &mut Frame, _: usize, _: usize, _: usize, _: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn hyperlink(f: &mut Frame, x: usize, y: usize, width: usize, url: &str) {
    use ratatui::buffer::CellDiffOption;
    use std::num::NonZeroU16;

    let a = f.area();
    if url.is_empty() || x >= a.width as usize || y >= a.height as usize {
        return;
    }
    // A control byte in the URL would end the sequence early.
    let url: String = url.chars().filter(|c| !c.is_control()).collect();
    let width = width.min(a.width as usize - x);
    let (x, y) = (a.x + x as u16, a.y + y as u16);
    let buffer = f.buffer_mut();
    let mut symbols: Vec<String> = (0..width as u16)
        .map(|dx| buffer[(x + dx, y)].symbol().to_string())
        .collect();
    while symbols
        .last()
        .is_some_and(|s| s.trim().is_empty() || s == "\\")
    {
        symbols.pop();
    }
    // One sequence per run of equally styled cells: a sequence takes the style
    // of its first cell.
    let mut start = 0;
    while start < symbols.len() {
        let style = buffer[(x + start as u16, y)].style();
        let run = (start..symbols.len())
            .take_while(|&dx| buffer[(x + dx as u16, y)].style() == style)
            .count();
        let text = symbols[start..start + run].concat();
        buffer[(x + start as u16, y)]
            .set_symbol(&format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\"))
            .set_diff_option(CellDiffOption::ForcedWidth(
                NonZeroU16::new(run as u16).expect("a run has at least one cell"),
            ));
        start += run;
    }
}

/// Write `s` at `(x, y)`, clipped to the frame.
pub fn put_styled(f: &mut Frame, x: usize, y: usize, s: &str, style: Style) {
    let a = f.area();
    if x >= a.width as usize || y >= a.height as usize {
        return;
    }
    f.buffer_mut().set_stringn(
        a.x + x as u16,
        a.y + y as u16,
        s,
        a.width as usize - x,
        style,
    );
}

pub fn put(f: &mut Frame, x: usize, y: usize, s: &str, fg: Color) {
    put_styled(f, x, y, s, text_style(fg));
}
/// Write `s` as a selectable label: bright and bold when selected.
pub fn put_selected(f: &mut Frame, x: usize, y: usize, s: &str, selected: bool) {
    let style = if selected {
        text_style(WHITE).add_modifier(Modifier::BOLD)
    } else {
        text_style(MUTED)
    };
    put_styled(f, x, y, s, style);
}

/// A rule of `width` dashes with a `+` at every mark that fits.
pub fn ruler(width: usize, marks: impl IntoIterator<Item = usize>) -> String {
    let mut line = vec!['-'; width];
    for mark in marks {
        if let Some(cell) = line.get_mut(mark) {
            *cell = '+';
        }
    }
    line.into_iter().collect()
}

/// Add `modifier` to the `width` cells at `(x, y)`.
pub fn add_modifier(f: &mut Frame, x: usize, y: usize, width: usize, modifier: Modifier) {
    let a = f.area();
    let end = (x + width).min(a.width as usize);
    if y >= a.height as usize {
        return;
    }
    for column in x..end {
        let cell = &mut f.buffer_mut()[(a.x + column as u16, a.y + y as u16)];
        cell.modifier.insert(modifier);
    }
}

pub fn rule(f: &mut Frame, y: usize, w: usize) {
    put(f, 1, y, &"-".repeat(w.saturating_sub(4)), DIM);
}
