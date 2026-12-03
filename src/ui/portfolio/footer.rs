//! The footer line:
//! `age.txt | pgp.txt | << o >> | made with <3 by me. | </> | ?!`

use super::page::{LinkTarget, PageLink};
use crate::content::{self, Document};

/// Divider, footer line, empty last row.
pub(super) const ROWS: usize = 3;

pub(super) struct Footer {
    pub text: String,
    /// `row` is 0.
    pub links: Vec<PageLink>,
}

/// Labels that shorten together.
struct Tier {
    age: &'static str,
    pgp: &'static str,
    /// Text before the link to me, the link, and the text after it.
    me: (&'static str, &'static str, &'static str),
    /// Previous, hub, next, and the space between them.
    ring: (&'static str, &'static str, &'static str, &'static str),
}

/// Widest first.
const TIERS: [Tier; 3] = [
    Tier {
        age: "age.txt",
        pgp: "pgp.txt",
        me: ("made with <3 by ", "me", "."),
        ring: ("<<", "o", ">>", " "),
    },
    Tier {
        age: "age",
        pgp: "pgp",
        me: ("made with <3 by ", "me", "."),
        ring: ("<<", "o", ">>", " "),
    },
    Tier {
        age: "age",
        pgp: "pgp",
        me: ("", "<3", ""),
        ring: ("<", "o", ">", ""),
    },
];

/// The first tier that fits `width`, or the last one.
pub(super) fn fit(width: usize) -> Footer {
    let mut tiers = TIERS.iter().map(build).peekable();
    loop {
        let footer = tiers.next().expect("TIERS is not empty");
        if footer.text.chars().count() <= width || tiers.peek().is_none() {
            return footer;
        }
    }
}

fn build(tier: &Tier) -> Footer {
    let ring = content::polyring();
    let (before, me, after) = tier.me;
    let mut line = Line::default();
    line.link(tier.age, LinkTarget::Document(Document::Age));
    line.end_segment();
    line.link(tier.pgp, LinkTarget::Document(Document::Pgp));
    line.end_segment();
    let (previous, hub, next, gap) = tier.ring;
    line.link(previous, LinkTarget::Url(&ring.previous));
    line.text(gap);
    line.link(hub, LinkTarget::Url(&ring.hub));
    line.text(gap);
    line.link(next, LinkTarget::Url(&ring.next));
    line.end_segment();
    line.text(before);
    line.link(me, LinkTarget::Document(Document::Me));
    line.text(after);
    line.end_segment();
    line.link("</>", LinkTarget::Url(content::STATIC_URL));
    line.end_segment();
    line.link("?!", LinkTarget::Help);
    line.end_segment();
    Footer {
        text: line.text.trim_end().to_string(),
        links: line.links,
    }
}

#[derive(Default)]
struct Line {
    text: String,
    links: Vec<PageLink>,
}

impl Line {
    fn text(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn link(&mut self, label: &str, target: LinkTarget) {
        let start = self.text.chars().count();
        self.text(label);
        self.links.push(PageLink {
            row: 0,
            start,
            end: start + label.chars().count(),
            target,
            italic: (0, 0),
        });
    }

    fn end_segment(&mut self) {
        self.text(" | ");
    }
}
