//! Ratatui rendering: a pure function of [`App`], one module per screen.

mod document;
mod help;
mod nav;
mod portfolio;
mod theme;
mod visuals;

use ratatui::buffer::Buffer;

use crate::app::{App, View};

pub use document::{document_lines, document_max_scroll};
pub use nav::{
    bar_fits, draw_header, draw_rail, nav_entries, nav_item_at, rail_item_at, section_named,
    section_of, NavEntry, NavItem, HEADER_ROWS, LOGO_COLUMNS, LOGO_ROW, RAIL_WIDTH,
};
pub use portfolio::{
    portfolio_page, section_count, LinkTarget, PageLink, PageRow, PortfolioPage, BODY_Y,
    FIXED_SECTIONS, FOOTER_X,
};
pub use theme::PAPER;

/// Draw the whole portfolio page without the navigation, for a frontend that
/// scrolls it as one image.
pub fn draw_page(frame: &mut Buffer, app: &App) {
    frame.reset();
    portfolio::draw_body(frame, app, 0);
}

pub fn draw(frame: &mut Buffer, app: &App) {
    frame.reset();
    if app.help {
        help::draw(frame);
        return;
    }
    match app.view {
        View::Portfolio(_) => portfolio::draw(frame, app),
        View::Document(document) => document::draw(frame, app, document),
        View::Lichen => visuals::draw_lichen(frame, &app.lichen),
    }
}
