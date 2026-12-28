use ratatui::buffer::Buffer;
use ratatui::style::{Color, Modifier, Style};

pub const WHITE: Color = Color::Rgb(235, 235, 235);
pub const MUTED: Color = Color::Rgb(130, 130, 130);
pub const DIM: Color = Color::Rgb(75, 75, 75);
/// The colours of the logo. They are the same in every scheme: the browser
/// does not invert a cell that has `PAPER`.
pub const PAPER: Color = Color::Rgb(255, 255, 255);
pub const INK: Color = Color::Rgb(0, 0, 0);
/// Terminals show the destination of a link; browsers have a status bar.
pub const SHOW_URLS: bool = cfg!(not(target_arch = "wasm32"));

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
pub fn hyperlink(_: &mut Buffer, _: usize, _: usize, _: usize, _: &str) {}

#[cfg(not(target_arch = "wasm32"))]
pub fn hyperlink(buffer: &mut Buffer, x: usize, y: usize, width: usize, url: &str) {
    use ratatui::buffer::CellDiffOption;
    use std::num::NonZeroU16;

    let a = buffer.area;
    if url.is_empty() || x >= a.width as usize || y >= a.height as usize {
        return;
    }
    // A control byte in the URL would end the sequence early.
    let mut url = crate::content::absolute(url);
    url.retain(|c| !c.is_control());
    let width = width.min(a.width as usize - x);
    let (x, y) = (a.x + x as u16, a.y + y as u16);
    let mut end = x + width as u16;
    while end > x && matches!(buffer[(end - 1, y)].symbol().trim(), "" | "\\") {
        end -= 1;
    }
    let mut start = x;
    while start < end {
        let style = buffer[(start, y)].style();
        let mut next = start;
        let mut text = String::new();
        while next < end && buffer[(next, y)].style() == style {
            text.push_str(buffer[(next, y)].symbol());
            next += 1;
        }
        buffer[(start, y)]
            .set_symbol(&format!("\x1b]8;;{url}\x1b\\{text}\x1b]8;;\x1b\\"))
            .set_diff_option(CellDiffOption::ForcedWidth(
                NonZeroU16::new(next - start).expect("a run has at least one cell"),
            ));
        start = next;
    }
}

/// Write `s` at `(x, y)`, clipped to the frame.
pub fn put_styled(f: &mut Buffer, x: usize, y: usize, s: &str, style: Style) {
    let a = f.area;
    if x >= a.width as usize || y >= a.height as usize {
        return;
    }
    f.set_stringn(
        a.x + x as u16,
        a.y + y as u16,
        s,
        a.width as usize - x,
        style,
    );
}

pub fn put(f: &mut Buffer, x: usize, y: usize, s: &str, fg: Color) {
    put_styled(f, x, y, s, text_style(fg));
}

/// Write a section heading. Its label, such as `<work>`, is darker.
pub fn put_heading(f: &mut Buffer, x: usize, y: usize, text: &str) {
    put(f, x, y, text, WHITE);
    if let Some(start) = text.find('<') {
        let column = text[..start].chars().count();
        put(f, x + column, y, &text[start..], MUTED);
    }
}

/// Write `s` as a selectable label: bright and bold when selected.
pub fn put_selected(f: &mut Buffer, x: usize, y: usize, s: &str, selected: bool) {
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
pub fn add_modifier(f: &mut Buffer, x: usize, y: usize, width: usize, modifier: Modifier) {
    let a = f.area;
    let end = (x + width).min(a.width as usize);
    if y >= a.height as usize {
        return;
    }
    for column in x..end {
        let cell = &mut f[(a.x + column as u16, a.y + y as u16)];
        cell.modifier.insert(modifier);
    }
}

pub fn rule(f: &mut Buffer, y: usize, w: usize) {
    put(f, 1, y, &"-".repeat(w.saturating_sub(4)), DIM);
}
