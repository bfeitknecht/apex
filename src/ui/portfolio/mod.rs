mod footer;
mod page;

use ratatui::buffer::Buffer;
use ratatui::style::Modifier;

use super::nav;
use super::theme::{
    add_modifier, hyperlink, put, put_heading, put_selected, ruler, DIM, MUTED, SHOW_URLS,
};
use crate::app::{App, Focus, Target};

pub(super) use page::BODY_X;
pub use page::{
    portfolio_page, section_count, LinkTarget, PageLink, PageRow, PortfolioPage, BODY_Y,
    FIXED_SECTIONS, FOOTER_X,
};

const GUTTER_X: usize = nav::RAIL_WIDTH;

pub(super) fn draw(f: &mut Buffer, app: &App) {
    let page = app.page();
    let scroll = app.scroll_offset.min(page.max_scroll());
    draw_body(f, app, scroll);
    if page.rail {
        let end = nav::HEADER_ROWS + page.rail_height(scroll);
        nav::draw_header(f, app);
        nav::draw_rail(f, app, nav::HEADER_ROWS..end.min(f.area.height as usize));
    } else {
        nav::draw(f, app);
    }
}

pub(super) fn draw_body(f: &mut Buffer, app: &App, scroll: usize) {
    let (width, height) = (f.area.width as usize, f.area.height as usize);
    let page = app.page();
    draw_gutter(f, page, scroll, height);
    let extra = height.saturating_sub(BODY_Y + page.viewport);
    for row in page.visible_rows(scroll, extra) {
        let y = BODY_Y + row - scroll;
        if row == page.footer_start {
            let marks = page.footer_marks.iter().copied();
            put(f, 1, y, &ruler(width.saturating_sub(1), marks), DIM);
        } else {
            draw_row(f, app, row, y);
        }
    }
}

/// The gutter runs to the bottom, except below the footer line.
fn draw_gutter(f: &mut Buffer, page: &PortfolioPage, scroll: usize, height: usize) {
    for y in BODY_Y - 1..height {
        let past_footer = y >= BODY_Y && scroll + y - BODY_Y >= page.footer_start + 2;
        if !past_footer {
            put(f, GUTTER_X, y, "|", DIM);
        }
    }
}

fn draw_row(f: &mut Buffer, app: &App, index: usize, y: usize) {
    let page = app.page();
    let row = &page.rows[index];
    let x = page.row_x(index);
    if row.heading {
        put_heading(f, x, y, &row.text);
    } else {
        put(f, x, y, &row.text, MUTED);
    }
    if index > page.footer_start {
        for (column, _) in row.text.chars().enumerate().filter(|(_, ch)| *ch == '|') {
            put(f, x + column, y, "|", DIM);
        }
    }
    for (i, link) in page
        .links
        .iter()
        .enumerate()
        .filter(|(_, l)| l.row == index)
    {
        let selected = app.focus == Some(Focus::Link(i)) || app.hovered == Some(Target::Link(i));
        if selected {
            put_selected(f, x + link.start, y, &row.slice(link.start, link.end), true);
            if SHOW_URLS && index < page.footer_start {
                put(f, x + link.end + 2, y, link.target.url(), MUTED);
            }
        }
        let (start, end) = link.italic;
        add_modifier(f, x + start, y, end - start, Modifier::ITALIC);
        hyperlink(
            f,
            x + link.start,
            y,
            link.end - link.start,
            link.target.url(),
        );
    }
}
