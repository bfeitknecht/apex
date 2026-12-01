//! The Unicode specimen and its metadata.

use ratatui::style::Color;
use ratatui::Frame;

use super::theme::{put, ruler, MUTED, WHITE};
use crate::app::App;
#[cfg(target_arch = "wasm32")]
use crate::app::FontStatus;
use crate::visuals::Unicode;

fn push_wrapped(lines: &mut Vec<String>, text: &str, width: usize) {
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        for ch in word.chars() {
            if line.chars().count() >= width {
                lines.push(std::mem::take(&mut line));
            }
            line.push(ch);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
}

/// The readable name of a font family id.
fn family_label(family: &str) -> String {
    match family {
        "NotoStudy" => "NOTO SANS".to_string(),
        "NotoSymbols" => "NOTO SYMBOLS".to_string(),
        "NotoSymbols2" => "NOTO SYMBOLS 2".to_string(),
        "NotoMath" => "NOTO MATH".to_string(),
        "BabelStoneHan" => "BABELSTONE HAN".to_string(),
        _ => match family.strip_prefix("NotoSans") {
            Some(script) => {
                let mut label = String::from("NOTO SANS ");
                for (i, c) in script.chars().enumerate() {
                    if i > 0 && c.is_ascii_uppercase() {
                        label.push(' ');
                    }
                    label.push(c.to_ascii_uppercase());
                }
                label
            }
            None => "GNU UNIFONT".to_string(),
        },
    }
}

/// A rule of `width` columns with a mark where `value` lies in `lo..=hi`.
fn position_bar(value: u32, lo: u32, hi: u32, width: usize) -> String {
    let offset = value.saturating_sub(lo) as u64 * (width - 1) as u64;
    let mark = (offset / hi.saturating_sub(lo).max(1) as u64) as usize;
    ruler(width, [mark.min(width - 1)])
}

/// Metadata lines under the specimen, and how many of them are the heading.
pub(super) fn unicode_metadata(unicode: &Unicode, width: usize) -> (Vec<String>, usize) {
    // Text wraps at 100 columns at most. The two position bars use the full
    // width of the metadata area.
    let bar_width = width.max(1);
    let width = width.clamp(1, 100);
    let code = unicode.glyph() as u32;
    let mut lines = Vec::new();
    let heading = format!(
        "U+{code:04X} {} ({})",
        unicode.name(),
        family_label(unicode.font_family())
    );
    push_wrapped(&mut lines, &heading, width);
    let heading_lines = lines.len();
    if let Some(block) = unicode.block() {
        lines.push(String::new());
        lines.push(position_bar(code, 0, 0x10ffff, bar_width));
        push_wrapped(&mut lines, "UNICODE U+0000..U+10FFFF", width);
        lines.push(String::new());
        lines.push(position_bar(code, block.start(), block.end(), bar_width));
        push_wrapped(
            &mut lines,
            &format!("BLOCK U+{:04X}..U+{:04X}", block.start(), block.end()),
            width,
        );
    }
    (lines, heading_lines)
}
pub(super) fn metadata_foreground(line: usize, heading_lines: usize) -> Color {
    if line < heading_lines {
        WHITE
    } else {
        MUTED
    }
}
pub struct UnicodeLayout {
    pub metadata_x: usize,
    pub metadata_y: usize,
    pub metadata_width: usize,
    pub glyph_x: usize,
    pub glyph_y: usize,
    pub glyph_width: usize,
    pub glyph_height: usize,
}
/// Where the enlarged specimen and its metadata go for a given viewport.
pub fn unicode_layout(unicode: &Unicode, width: usize, height: usize) -> UnicodeLayout {
    let metadata_width = width.saturating_sub(4);
    let (lines, _) = unicode_metadata(unicode, metadata_width);
    let y = height.saturating_sub(lines.len() + 1).max(6);
    UnicodeLayout {
        metadata_x: 2,
        metadata_y: y,
        metadata_width,
        glyph_x: 2,
        glyph_y: 1,
        glyph_width: width.saturating_sub(4),
        glyph_height: y.saturating_sub(2),
    }
}

/// The Unicode specimen: metadata everywhere, plus the glyph in the terminal.
pub(super) fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let (width, height) = (area.width as usize, area.height as usize);
    let Some(unicode) = app.unicode.as_ref() else {
        put(frame, 1, 1, "unicode catalogue not loaded", MUTED);
        return;
    };
    let layout = unicode_layout(unicode, width, height);
    let (lines, heading_lines) = unicode_metadata(unicode, layout.metadata_width);
    for (index, line) in lines.iter().enumerate() {
        put(
            frame,
            layout.metadata_x,
            layout.metadata_y + index,
            line,
            metadata_foreground(index, heading_lines),
        );
    }
    // A terminal cannot scale a glyph. It shows the glyph once at the top of the
    // specimen area and leaves the rest empty.
    #[cfg(not(target_arch = "wasm32"))]
    put(
        frame,
        layout.glyph_x + 2,
        layout.glyph_y + 1,
        &unicode.glyph().to_string(),
        WHITE,
    );
    #[cfg(target_arch = "wasm32")]
    if app.unicode_font_status == FontStatus::Failed {
        put(frame, 1, 1, "font unavailable", MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapped_unicode_heading_keeps_its_foreground() {
        assert_eq!(metadata_foreground(0, 2), WHITE);
        assert_eq!(metadata_foreground(1, 2), WHITE);
        assert_eq!(metadata_foreground(2, 2), MUTED);
    }

    #[test]
    fn unicode_bars_span_the_full_width() {
        // Wider than the 100-column cap of the text.
        let width = 180;
        for seed in 0..32 {
            let unicode = Unicode::new(seed);
            if unicode.block().is_none() {
                continue;
            }
            let (lines, _) = unicode_metadata(&unicode, width);
            let bars: Vec<_> = lines
                .iter()
                .filter(|line| !line.is_empty() && line.chars().all(|c| c == '-' || c == '+'))
                .collect();
            assert_eq!(bars.len(), 2);
            assert!(bars.iter().all(|bar| bar.len() == width));
            assert!(lines.iter().all(|line| line.chars().count() <= width));
        }
    }
}
