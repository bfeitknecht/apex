//! The published text: `content/`, shared with the static version.
//!
//! `build.rs` parses the TOML files at build time into the statics below, so
//! the rest of the crate uses `&'static str` and no binary parses TOML.

/// A labelled URL. An empty `url` has no target yet.
#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub label: &'static str,
    pub url: &'static str,
}

impl Link {
    /// Whether the URL is on a subdomain of this site.
    pub fn is_subdomain(&self) -> bool {
        let host = |url: &'static str| url.split('/').nth(2).unwrap_or_default();
        host(self.url).ends_with(&format!(".{}", host(SITE_URL)))
    }
}

/// A project in the form that the terminal needs: one line, no final period.
#[derive(Clone, Copy, Debug)]
pub struct Project {
    pub name: &'static str,
    pub summary: &'static str,
    pub url: &'static str,
}

/// Everything the site says, in the shape the UI wants.
pub struct Profile {
    pub name: &'static str,
    pub email: &'static str,
    pub eyebrow: &'static str,
    /// The first lines of the dynamic version, and the description of the static one.
    pub description: &'static str,
    /// The shared paragraph, exactly as written.
    pub about: &'static str,
    /// The same paragraph in lowercase, for the terminal.
    pub about_terminal: &'static str,
    /// The sections of the dynamic version after about, projects and contact.
    pub sections: &'static [Section],
    pub links: &'static [Link],
    pub contacts: &'static [Link],
    pub projects: &'static [Project],
}

/// A section of prose. A word in `*` in the source links to the destination
/// of that name.
#[derive(Clone, Copy, Debug)]
pub struct Section {
    pub title: &'static str,
    /// Without the marks.
    pub text: &'static str,
    pub links: &'static [Mark],
}

/// A linked word: its `occurrence` (counted from 0) in the text.
#[derive(Clone, Copy, Debug)]
pub struct Mark {
    pub word: &'static str,
    pub occurrence: usize,
    pub url: &'static str,
}

// PROFILE and POLYRING, written by build.rs.
include!(concat!(env!("OUT_DIR"), "/content.rs"));

/// The published definition of this site.
pub fn profile() -> &'static Profile {
    &PROFILE
}

/// The origin of the site. Terminal links need absolute URLs.
pub const SITE_URL: &str = "https://0xbf.ch";

/// `url` as an absolute URL: a root-relative path gets [`SITE_URL`].
pub fn absolute(url: &str) -> String {
    if url.starts_with('/') {
        format!("{SITE_URL}{url}")
    } else {
        url.to_string()
    }
}

/// Polyring, the ETH Zurich webring: the hub and this site's two neighbours
/// (`content/polyring.toml`, refreshed by `just polyring`).
pub struct Polyring {
    pub hub: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
}

/// The ring links.
pub fn polyring() -> &'static Polyring {
    &POLYRING
}

/// The static version of the site (plain HTML): `boot.js` keeps it when the
/// URL has `?static`. The browser opens it in the same tab; a terminal gets
/// the absolute URL.
pub const STATIC_URL: &str = "/?static";

/// A footer document that opens inside the terminal instead of in a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Document {
    Age,
    Pgp,
    Me,
}

impl Document {
    pub const fn title(self) -> &'static str {
        match self {
            Self::Age => "age.txt",
            Self::Pgp => "pgp.txt",
            Self::Me => "me",
        }
    }

    pub const fn text(self) -> &'static str {
        match self {
            Self::Age => include_str!("../content/age.txt"),
            Self::Pgp => include_str!("../content/pgp.txt"),
            Self::Me => include_str!("../content/portrait.txt"),
        }
    }

    /// Where the document root serves it. The portrait is terminal only.
    pub const fn url(self) -> &'static str {
        match self {
            Self::Age => "/age.txt",
            Self::Pgp => "/pgp.txt",
            Self::Me => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profile_is_populated() {
        let profile = profile();
        assert!(!profile.name.is_empty());
        assert!(!profile.description.is_empty());
        assert!(!profile.about.is_empty());
        assert!(!profile.sections.is_empty());
    }

    #[test]
    fn destinations_are_absolute() {
        let profile = profile();
        assert!(!profile.links.is_empty());
        for link in profile.links {
            assert!(!link.label.is_empty());
            assert!(
                link.url.starts_with("https://"),
                "{} is not absolute",
                link.label
            );
        }
    }

    #[test]
    fn every_section_links_its_marked_words() {
        for section in profile().sections {
            assert!(!section.links.is_empty(), "{}", section.title);
            assert!(!section.text.contains('*'), "{}", section.title);
        }
    }

    #[test]
    fn only_other_hosts_of_the_site_are_subdomains() {
        let is_subdomain = |url| Link { label: "", url }.is_subdomain();
        assert!(is_subdomain("https://blog.0xbf.ch/posts"));
        assert!(!is_subdomain("https://0xbf.ch/cv"));
        assert!(!is_subdomain("https://github.com/0xbf.ch"));
        assert!(!is_subdomain("https://not0xbf.ch"));
        assert!(!is_subdomain(""));
    }

    #[test]
    fn contacts_and_projects_are_absolute_or_intentionally_empty() {
        let profile = profile();
        assert!(!profile.contacts.is_empty());
        assert!(!profile.projects.is_empty());
        for url in profile
            .contacts
            .iter()
            .map(|contact| contact.url)
            .chain(profile.projects.iter().map(|project| project.url))
        {
            assert!(url.is_empty() || url.starts_with("https://") || url.starts_with("mailto:"));
        }
    }

    #[test]
    fn terminal_copy_is_lowercase() {
        let profile = profile();
        assert_eq!(
            profile.about_terminal,
            profile.about_terminal.to_lowercase()
        );
    }

    #[test]
    fn published_documents_are_not_empty() {
        for document in [Document::Age, Document::Pgp, Document::Me] {
            assert!(!document.text().trim().is_empty(), "{}", document.title());
        }
    }

    #[test]
    fn artifacts_are_root_relative() {
        assert!(Document::Age.url().starts_with('/'));
        assert!(Document::Pgp.url().starts_with('/'));
    }

    #[test]
    fn polyring_links_are_absolute_and_distinct() {
        let ring = polyring();
        for url in [ring.hub, ring.previous, ring.next] {
            assert!(url.starts_with("https://"), "{url}");
        }
        assert_ne!(ring.previous, ring.next);
    }
}
