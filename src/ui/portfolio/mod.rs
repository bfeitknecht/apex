//! The portfolio page.
//!
//! [`portfolio_page`] lays the page out for a viewport. Scrolling, hit testing
//! and drawing all use that layout.

mod footer;
mod page;

use ratatui::Frame;

use super::nav;
use super::theme::{hyperlink, label_style, put, put_styled, ruler, DIM, MUTED, SHOW_URLS, WHITE};
use crate::app::{App, Focus, Target};
use crate::content;

pub use page::{
    portfolio_page, LinkTarget, PageLink, PageRow, PortfolioPage, BODY_Y, FOOTER_X, SECTIONS,
};
pub(super) use page::{CLICK, HIRE};

/// Column of the line that runs down the left side.
const GUTTER_X: usize = 5;

pub(super) fn draw(f: &mut Frame, app: &App) {
    let (width, height) = (f.area().width as usize, f.area().height as usize);
    let page = portfolio_page(width, height);
    let scroll = app.scroll_offset.min(page.max_scroll());
    nav::draw(f, app);
    draw_gutter(f, &page, scroll, height);
    for row in page.visible_rows(scroll) {
        let y = BODY_Y + row - scroll;
        if row == page.footer_start {
            let marks = page.footer_marks.iter().copied();
            put(f, 1, y, &ruler(width.saturating_sub(1), marks), DIM);
        } else {
            draw_row(f, app, &page, row, y);
        }
    }
}

/// The gutter runs to the bottom, except over the empty last row of the page.
fn draw_gutter(f: &mut Frame, page: &PortfolioPage, scroll: usize, height: usize) {
    let end = scroll == page.max_scroll();
    for y in BODY_Y - 1..height {
        let past_footer = end && y >= BODY_Y && scroll + y - BODY_Y == page.rows.len() - 1;
        if !past_footer {
            put(f, GUTTER_X, y, "|", DIM);
        }
    }
}

fn draw_row(f: &mut Frame, app: &App, page: &PortfolioPage, index: usize, y: usize) {
    let row = &page.rows[index];
    let x = page.row_x(index);
    put(f, x, y, &row.text, if row.heading { WHITE } else { MUTED });
    if index > page.footer_start {
        for (column, _) in row.text.chars().enumerate().filter(|(_, ch)| *ch == '|') {
            put(f, x + column, y, "|", DIM);
        }
    }
    let links = || {
        page.links
            .iter()
            .enumerate()
            .filter(|(_, l)| l.row == index)
    };
    for (i, link) in links() {
        let selected = app.focus == Some(Focus::Link(i)) || app.hovered == Some(Target::Link(i));
        let text = row.slice(link.start, link.end);
        // The `\` at the end of a row is not part of the label.
        let label = text.trim_end_matches(['\\', ' ']);
        put_styled(f, x + link.start, y, &text, label_style(selected, false));
        put_styled(f, x + link.start, y, label, label_style(selected, true));
        if selected && SHOW_URLS && index < page.footer_start {
            put(f, x + link.end + 2, y, link.target.url(), MUTED);
        }
    }
    // Last, so that the selection style is already in the cells.
    for (_, link) in links() {
        let url = content::absolute(link.target.url());
        hyperlink(f, x + link.start, y, link.end - link.start, &url);
    }
}
