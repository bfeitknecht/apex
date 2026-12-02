//! Ratatui rendering: a pure function of [`App`], one module per screen.

mod document;
mod help;
mod menu;
mod nav;
mod portfolio;
mod theme;
mod unicode;
mod visuals;

use ratatui::widgets::Clear;
use ratatui::Frame;

use crate::app::{App, View};

pub use document::{document_lines, document_max_scroll};
pub use menu::visual_ranges;
pub use nav::{nav_entries, nav_item_at, NavEntry, NavItem, HEADER_ROWS, LOGO_COLUMNS, LOGO_ROW};
pub use portfolio::{
    portfolio_page, section_count, LinkTarget, PageLink, PageRow, PortfolioPage, BODY_Y,
    FIXED_SECTIONS, FOOTER_X,
};
pub use unicode::{unicode_layout, UnicodeLayout};

/// Draw the current view.
pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Clear, area);
    if app.help {
        help::draw(frame);
        return;
    }
    match app.view {
        View::Portfolio(_) => portfolio::draw(frame, app),
        View::Document(document) => document::draw(frame, app, document),
        View::Visuals => menu::draw(frame, app),
        View::Unicode => unicode::draw(frame, app),
        View::Lichen => visuals::draw_lichen(frame, &app.lichen),
        View::Fractal => visuals::draw_fractal(frame, &app.fractal),
        View::Crash => visuals::draw_crash(frame, &app.crash),
    }
}
