//! The help box.

use ratatui::layout::{Alignment, Rect};
use ratatui::widgets::{Block, Clear};
use ratatui::Frame;

use super::theme::{put, MUTED, WHITE};

/// A title and its (label, text) rows.
type Group = (&'static str, &'static [(&'static str, &'static str)]);

const TITLE: &str = " help ";
const GROUPS: &[Group] = &[
    (
        "navigation",
        &[
            ("h / l", "previous / next section"),
            ("j / k", "scroll"),
            ("1 - n", "jump to section n"),
            ("tab / n", "next link"),
            ("S-tab / N", "previous link"),
            ("enter", "open link"),
        ],
    ),
    ("ssh", &[("connect", "ssh -p 2222 0xbf.ch")]),
    (
        "easter eggs",
        &[("tab to ^@, enter x3", "lichen"), ("<< o >>", "polyring")],
    ),
    (
        "keys",
        &[("?", "toggle help"), ("esc", "close"), ("q", "quit")],
    ),
];

/// Columns between the labels and the texts.
const GAP: usize = 3;

fn rows() -> impl Iterator<Item = &'static (&'static str, &'static str)> {
    GROUPS.iter().flat_map(|(_, rows)| rows.iter())
}

fn width(text: &str) -> usize {
    text.chars().count()
}

/// The centred box, clipped to `area`. `text_column` is the label column plus the gap.
fn layout(area: Rect, text_column: usize) -> Rect {
    let content = rows()
        .map(|(_, text)| text_column + width(text))
        .chain(GROUPS.iter().map(|(title, _)| width(title)))
        .chain([width(TITLE) + 2])
        .max()
        .unwrap_or(0);
    // Two borders and a space inside each. Every group has a title and a blank row.
    let columns = (content + 4).min(area.width as usize) as u16;
    let lines = (3 + GROUPS.len() * 2 + rows().count()).min(area.height as usize) as u16;
    Rect {
        x: (area.width - columns) / 2,
        y: (area.height - lines).saturating_sub(1) / 2 + 1,
        width: columns,
        height: lines,
    }
}

pub(super) fn draw(frame: &mut Frame) {
    let text_column = rows().map(|(label, _)| width(label)).max().unwrap_or(0) + GAP;
    let area = layout(frame.area(), text_column);
    frame.render_widget(Clear, area);
    frame.render_widget(
        Block::bordered()
            .title(TITLE)
            .title_alignment(Alignment::Center),
        area,
    );

    let x = area.x as usize + 2;
    let top = area.y as usize + 2;
    let bottom = ((area.y + area.height) as usize).saturating_sub(2);
    let mut y = top;
    for (title, rows) in GROUPS {
        if y < bottom {
            put(frame, x, y, title, WHITE);
        }
        y += 1;
        for (label, text) in *rows {
            if y < bottom {
                put(frame, x, y, &format!("{label:<text_column$}"), MUTED);
                put(frame, x + text_column, y, text, WHITE);
            }
            y += 1;
        }
        y += 1;
    }
}
