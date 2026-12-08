//! The layout of the portfolio page.

use std::ops::Range;

use super::footer;
use crate::content::{self, Document, Profile, Section};
use crate::text::{word_columns, wrap_lines};

/// Sections before the ones from `content`: about, projects, contact.
pub const FIXED_SECTIONS: usize = 3;

/// The number of sections. The index after the last one opens the hidden menu.
pub fn section_count() -> usize {
    FIXED_SECTIONS + content::profile().sections.len()
}

/// First screen row of the page.
pub const BODY_Y: usize = 4;
/// Screen columns of the body text and of the footer.
pub const BODY_X: usize = 8;
pub const FOOTER_X: usize = 7;

/// What a link opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkTarget {
    Url(&'static str),
    Document(Document),
    Help,
}

impl LinkTarget {
    /// Empty when there is nothing to open in a browser.
    pub fn url(self) -> &'static str {
        match self {
            Self::Url(url) => url,
            Self::Document(document) => document.url(),
            Self::Help => "",
        }
    }
}

/// A link and its columns within its row.
#[derive(Clone, Copy, Debug)]
pub struct PageLink {
    pub row: usize,
    pub start: usize,
    pub end: usize,
    pub target: LinkTarget,
    /// Columns drawn in italic, empty for none.
    pub italic: (usize, usize),
}

#[derive(Clone, Debug)]
pub struct PageRow {
    pub text: String,
    pub heading: bool,
}

impl PageRow {
    /// The characters in the columns `start..end`.
    pub fn slice(&self, start: usize, end: usize) -> String {
        self.text.chars().skip(start).take(end - start).collect()
    }
}

pub struct PortfolioPage {
    pub rows: Vec<PageRow>,
    /// First row of every section.
    pub offsets: Vec<usize>,
    pub links: Vec<PageLink>,
    /// Row of the footer divider.
    pub footer_start: usize,
    /// Columns of the `+` marks in the divider.
    pub footer_marks: Vec<usize>,
    /// Visible rows.
    pub viewport: usize,
}

impl PortfolioPage {
    /// Screen column where `row` starts.
    pub fn row_x(&self, row: usize) -> usize {
        if row > self.footer_start {
            FOOTER_X
        } else {
            BODY_X
        }
    }

    pub fn max_scroll(&self) -> usize {
        self.rows.len().saturating_sub(self.viewport)
    }

    /// The section in view at `scroll`.
    pub fn active(&self, scroll: usize) -> usize {
        self.offsets
            .iter()
            .rposition(|&offset| offset <= scroll)
            .unwrap_or(0)
    }

    /// Rows on screen, and `extra` rows below them. The footer shows only at
    /// the end of the page.
    pub fn visible_rows(&self, scroll: usize, extra: usize) -> Range<usize> {
        let end = if scroll == self.max_scroll() {
            self.rows.len()
        } else {
            self.footer_start
        };
        scroll..end.min(scroll + self.viewport + extra)
    }

    /// The link at a screen position.
    pub fn link_at(&self, scroll: usize, x: usize, y: usize) -> Option<usize> {
        let row = scroll + y.checked_sub(BODY_Y)?;
        if row >= self.footer_start && scroll != self.max_scroll() {
            return None;
        }
        let column = x.checked_sub(self.row_x(row))?;
        self.links
            .iter()
            .position(|link| link.row == row && (link.start..link.end).contains(&column))
    }
}

/// Lay out the page for a terminal of `width` by `height`.
pub fn portfolio_page(width: usize, height: usize) -> PortfolioPage {
    let profile = content::profile();
    let viewport = height.saturating_sub(BODY_Y).max(1);
    let mut page = Builder::new(width.saturating_sub(12).max(1));
    let mut offsets = vec![
        page.section(|page| about(page, profile)),
        page.section(|page| projects(page, profile)),
        page.section(|page| contact(page, profile)),
    ];
    for section in profile.sections {
        offsets.push(page.section(|page| prose(page, section)));
    }
    // Every section can scroll to the top, even on a tall screen.
    let last = offsets.last().copied().unwrap_or_default();
    let body = (last + viewport).saturating_sub(footer::ROWS);
    page.pad_to(body);
    let (footer_start, footer_marks) = page.footer();
    PortfolioPage {
        rows: page.rows,
        offsets,
        links: page.links,
        footer_start,
        footer_marks,
        viewport,
    }
}

fn about(page: &mut Builder, profile: &Profile) {
    page.heading("= 0xbf.ch");
    page.paragraph(&profile.description.to_lowercase());
    page.blank();
    page.heading(&format!("== {}!", profile.eyebrow.to_lowercase()));
    if !profile.about_terminal.is_empty() {
        page.paragraph(profile.about_terminal);
    }
}

fn projects(page: &mut Builder, profile: &Profile) {
    page.heading("== cool stuff");
    for (index, project) in profile.projects.iter().enumerate() {
        let summary = match project.summary {
            "" => String::new(),
            summary => format!(" - {summary}"),
        };
        let number = format!("#{:02}  ", index + 1);
        let indent = " ".repeat(5);
        let text = format!("{}{summary} \\", project.name);
        let name = (number.len(), number.len() + project.name.chars().count());
        for (line, part) in page.wrap(&text, number.len()).into_iter().enumerate() {
            let (prefix, italic) = if line == 0 {
                (&number, name)
            } else {
                (&indent, (0, 0))
            };
            page.link_row(format!("{prefix}{part}"), project.url, italic);
        }
    }
}

fn contact(page: &mut Builder, profile: &Profile) {
    page.heading("== get in touch");
    for contact in profile.contacts {
        let label = (0, contact.label.chars().count());
        page.link_row(format!("{} \\", contact.label), contact.url, label);
    }
}

fn prose(page: &mut Builder, section: &Section) {
    page.heading(&format!("== {}", section.title));
    let mut seen = vec![0; section.links.len()];
    for line in page.wrap(section.text, 0) {
        for (mark, seen) in section.links.iter().zip(&mut seen) {
            for start in word_columns(&line, mark.word) {
                if *seen == mark.occurrence {
                    page.link(start, start + mark.word.chars().count(), mark.url);
                }
                *seen += 1;
            }
        }
        page.row(line);
    }
}

/// Collects rows from top to bottom. A link belongs to the row that follows it.
struct Builder {
    width: usize,
    rows: Vec<PageRow>,
    links: Vec<PageLink>,
}

impl Builder {
    fn new(width: usize) -> Self {
        Self {
            width,
            rows: Vec::new(),
            links: Vec::new(),
        }
    }

    /// Add a section after two blank rows. Returns its first row.
    fn section(&mut self, build: impl FnOnce(&mut Self)) -> usize {
        if !self.rows.is_empty() {
            self.blank();
            self.blank();
        }
        let start = self.rows.len();
        build(self);
        start
    }

    fn push(&mut self, text: String, heading: bool) {
        self.rows.push(PageRow { text, heading });
    }

    fn row(&mut self, text: String) {
        self.push(text, false);
    }

    fn blank(&mut self) {
        self.row(String::new());
    }

    fn heading(&mut self, text: &str) {
        self.push(text.to_string(), true);
        self.blank();
    }

    fn wrap(&self, text: &str, indent: usize) -> Vec<String> {
        wrap_lines(text, self.width.saturating_sub(indent).max(1))
    }

    fn paragraph(&mut self, text: &str) {
        for line in self.wrap(text, 0) {
            self.row(line);
        }
    }

    /// Add a link to the next row, unless it has no URL.
    fn link(&mut self, start: usize, end: usize, url: &'static str) {
        if !url.is_empty() {
            self.links.push(PageLink {
                row: self.rows.len(),
                start,
                end,
                target: LinkTarget::Url(url),
                italic: (start, end),
            });
        }
    }

    /// Add a row that is a link over its whole width.
    fn link_row(&mut self, text: String, url: &'static str, italic: (usize, usize)) {
        self.link(0, text.chars().count(), url);
        if let Some(link) = self
            .links
            .last_mut()
            .filter(|link| link.row == self.rows.len())
        {
            link.italic = italic;
        }
        self.row(text);
    }

    fn pad_to(&mut self, rows: usize) {
        while self.rows.len() < rows {
            self.blank();
        }
    }

    /// Add the divider, the footer line and the empty last row. Returns the row
    /// of the divider and the columns of its marks.
    fn footer(&mut self) -> (usize, Vec<usize>) {
        let footer = footer::fit(self.width);
        let start = self.rows.len();
        self.blank();
        let row = self.rows.len();
        let links = footer.links.into_iter();
        self.links
            .extend(links.map(|link| PageLink { row, ..link }));
        let pipes = footer.text.chars().enumerate().filter(|(_, c)| *c == '|');
        let marks = std::iter::once(4)
            .chain(pipes.map(|(column, _)| column + FOOTER_X - 1))
            .collect();
        self.row(footer.text);
        self.blank();
        (start, marks)
    }
}
