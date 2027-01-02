use std::ops::Range;

use super::footer;
use super::nav::{section_label, HEADER_ROWS};
use crate::content::{self, Document, Profile, Section};
use crate::text::{word_columns, wrap_lines};

/// Sections before the ones from `content`: about, projects, contact.
pub const FIXED_SECTIONS: usize = 3;

pub fn section_count() -> usize {
    FIXED_SECTIONS + content::PROFILE.sections.len()
}

/// A heading and the blank row below it.
const HEADING_ROWS: usize = 2;
/// First screen row of the page.
pub const BODY_Y: usize = 4;
/// Screen columns of the body text and of the footer.
pub const BODY_X: usize = 8;
pub const FOOTER_X: usize = 7;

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
    pub fn slice(&self, start: usize, end: usize) -> String {
        self.text.chars().skip(start).take(end - start).collect()
    }
}

pub struct PortfolioPage {
    pub rows: Vec<PageRow>,
    /// The scroll position of every section.
    pub offsets: Vec<usize>,
    /// The scroll position from which each heading is out of view, and its text.
    headings: Vec<(usize, String)>,
    pub links: Vec<PageLink>,
    /// Row of the footer divider.
    pub footer_start: usize,
    /// Columns of the `+` marks in the divider.
    pub footer_marks: Vec<usize>,
    pub viewport: usize,
    /// The page is next to the rail, below a header with the current heading.
    pub rail: bool,
}

impl PortfolioPage {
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

    pub fn active(&self, scroll: usize) -> usize {
        self.offsets
            .iter()
            .rposition(|&offset| offset <= scroll)
            .unwrap_or(0)
    }

    /// Rows on screen, and `extra` rows below them. Next to the rail, the row
    /// above `scroll` shows below the header, and the footer scrolls into view.
    /// Elsewhere the footer shows only at the end of the page.
    pub fn visible_rows(&self, scroll: usize, extra: usize) -> Range<usize> {
        let end = if self.rail || scroll == self.max_scroll() {
            self.rows.len()
        } else {
            self.footer_start
        };
        let start = scroll.saturating_sub(usize::from(self.rail));
        start..end.min(scroll + self.viewport + extra)
    }

    /// The last heading above the text at `scroll`, for the header of the rail.
    pub fn heading_at(&self, scroll: usize) -> &str {
        self.headings
            .iter()
            .rfind(|(from, _)| *from <= scroll)
            .map_or("", |(_, text)| text)
    }

    /// The rows of the rail, when the browser scrolled `scroll` rows. It ends
    /// above the divider of the footer.
    pub fn rail_height(&self, scroll: usize) -> usize {
        let footer = (BODY_Y + self.footer_start).saturating_sub(scroll);
        // The last row can show in part.
        footer.min(BODY_Y + self.viewport + 1) - HEADER_ROWS
    }

    pub fn link_at(&self, scroll: usize, x: usize, y: usize) -> Option<usize> {
        // Rows of the page scroll through the row below the header of the rail.
        if y < BODY_Y && !self.rail {
            return None;
        }
        let row = (scroll + y).checked_sub(BODY_Y)?;
        if row >= self.footer_start && !self.rail && scroll != self.max_scroll() {
            return None;
        }
        let column = x.checked_sub(self.row_x(row))?;
        self.links
            .iter()
            .position(|link| link.row == row && (link.start..link.end).contains(&column))
    }
}

pub fn portfolio_page(width: usize, height: usize, rail: bool) -> PortfolioPage {
    let profile = &content::PROFILE;
    let viewport = height.saturating_sub(BODY_Y).max(1);
    let mut page = Builder {
        width: width.saturating_sub(BODY_X + 4).max(1),
        ..Builder::default()
    };
    let mut offsets = vec![
        page.section(|page| about(page, profile, rail)),
        page.section(|page| projects(page, profile)),
        page.section(|page| contact(page, profile)),
    ];
    for (index, section) in profile.sections.iter().enumerate() {
        offsets.push(page.section(|page| prose(page, section, FIXED_SECTIONS + index)));
    }
    if rail {
        // The header shows the heading: go to the text below it.
        for offset in &mut offsets[1..] {
            *offset += HEADING_ROWS;
        }
    }
    // Every section can scroll to the top, even on a tall screen.
    let last = offsets.last().copied().unwrap_or_default();
    // The browser keeps its own space below the page.
    let footer_rows = if rail { footer::ROWS - 1 } else { footer::ROWS };
    let body = (last + viewport).saturating_sub(footer_rows);
    while page.rows.len() < body {
        page.blank();
    }
    let (footer_start, footer_marks) = page.footer();
    page.rows.truncate(footer_start + footer_rows);
    PortfolioPage {
        rows: page.rows,
        offsets,
        headings: page.headings,
        links: page.links,
        footer_start,
        footer_marks,
        viewport,
        rail,
    }
}

fn about(page: &mut Builder, profile: &Profile, rail: bool) {
    let title = "= 0xbf.ch";
    if rail {
        page.headings.push((0, title.to_string()));
    } else {
        page.heading(title);
    }
    page.paragraph(profile.description);
    page.blank();
    page.section_heading(&format!("== {}!", profile.eyebrow), 0);
    page.paragraph(profile.about);
}

fn projects(page: &mut Builder, profile: &Profile) {
    page.section_heading("== cool stuff", 1);
    for (index, project) in profile.projects.iter().enumerate() {
        let summary = match project.summary {
            "" => String::new(),
            summary => format!(" - {summary}"),
        };
        let number = format!("#{:02}  ", index + 1);
        let indent = " ".repeat(number.len());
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
        if let Some(source) = project.source {
            page.link_row(format!("{indent}[source]"), source, (0, 0));
        }
    }
}

fn contact(page: &mut Builder, profile: &Profile) {
    page.section_heading("== get in touch", 2);
    for contact in profile.contacts {
        let label = (0, contact.label.chars().count());
        page.link_row(format!("{} \\", contact.label), contact.url, label);
    }
}

fn prose(page: &mut Builder, section: &Section, index: usize) {
    page.section_heading(&format!("== {}", section.title), index);
    let mut seen = vec![0; section.links.len()];
    for line in page.wrap(section.text, 0) {
        for (mark, seen) in section.links.iter().zip(&mut seen) {
            for start in word_columns(&line, mark.word) {
                if *seen == mark.occurrence {
                    let end = start + mark.word.chars().count();
                    page.link(start, end, mark.url, (start, end));
                }
                *seen += 1;
            }
        }
        page.row(line);
    }
}

/// A link belongs to the next row.
#[derive(Default)]
struct Builder {
    width: usize,
    rows: Vec<PageRow>,
    links: Vec<PageLink>,
    headings: Vec<(usize, String)>,
}

impl Builder {
    fn section(&mut self, build: impl FnOnce(&mut Self)) -> usize {
        if !self.rows.is_empty() {
            self.blank();
            self.blank();
        }
        let start = self.rows.len();
        build(self);
        start
    }

    fn row(&mut self, text: String) {
        self.rows.push(PageRow {
            text,
            heading: false,
        });
    }

    fn blank(&mut self) {
        self.row(String::new());
    }

    fn heading(&mut self, text: &str) {
        let hidden = self.rows.len() + HEADING_ROWS;
        self.headings.push((hidden, text.to_string()));
        self.rows.push(PageRow {
            text: text.to_string(),
            heading: true,
        });
        self.blank();
    }

    /// A heading with the navigation label of its section, as a label in Typst.
    fn section_heading(&mut self, text: &str, section: usize) {
        let labelled = format!("{text} <{}>", section_label(section));
        let fits = labelled.chars().count() <= self.width;
        self.heading(if fits { &labelled } else { text });
    }

    fn wrap(&self, text: &str, indent: usize) -> Vec<String> {
        wrap_lines(text, self.width.saturating_sub(indent))
    }

    fn paragraph(&mut self, text: &str) {
        for line in self.wrap(text, 0) {
            self.row(line);
        }
    }

    fn link(&mut self, start: usize, end: usize, url: &'static str, italic: (usize, usize)) {
        if !url.is_empty() {
            self.links.push(PageLink {
                row: self.rows.len(),
                start,
                end,
                target: LinkTarget::Url(url),
                italic,
            });
        }
    }

    fn link_row(&mut self, text: String, url: &'static str, italic: (usize, usize)) {
        self.link(0, text.chars().count(), url, italic);
        self.row(text);
    }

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
