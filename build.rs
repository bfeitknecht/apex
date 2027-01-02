//! Parse `content/*.toml` at build time into Rust statics (`src/content.rs`
//! includes them). The binaries, the wasm above all, need no TOML parser.

use std::fmt::Write;
use std::{env, fs, path::Path};

#[path = "src/text.rs"]
#[allow(dead_code)]
mod text;

#[derive(serde::Deserialize)]
struct Entry {
    label: String,
    nav: Option<String>,
    #[serde(default)]
    url: String,
}

#[derive(serde::Deserialize)]
struct RawSection {
    title: String,
    text: String,
}

#[derive(serde::Deserialize)]
struct RawProfile {
    eyebrow: String,
    description: String,
    about: String,
    #[serde(default)]
    section: Vec<RawSection>,
    #[serde(default)]
    link: Vec<Entry>,
    #[serde(default)]
    contact: Vec<Entry>,
}

#[derive(serde::Deserialize)]
struct RawProject {
    name: String,
    source: Option<String>,
    #[serde(default)]
    summary: String,
    #[serde(default)]
    url: String,
}

#[derive(serde::Deserialize)]
struct RawProjects {
    #[serde(default)]
    project: Vec<RawProject>,
}

#[derive(serde::Deserialize)]
struct RawPolyring {
    hub: String,
    previous: String,
    next: String,
}

fn read<T: serde::de::DeserializeOwned>(path: &str) -> T {
    println!("cargo:rerun-if-changed={path}");
    let text = fs::read_to_string(path).unwrap_or_else(|error| panic!("{path}: {error}"));
    toml::from_str(&text).unwrap_or_else(|error| panic!("{path}: {error}"))
}

fn links(entries: &[Entry]) -> String {
    let mut out = String::from("&[");
    for entry in entries {
        let (label, url) = (entry.label.trim(), entry.url.trim());
        let nav = entry.nav.as_deref().unwrap_or(label);
        write!(
            out,
            "Link {{ label: {label:?}, nav: {nav:?}, url: {url:?} }},"
        )
        .unwrap();
    }
    out + "]"
}

fn main() {
    println!("cargo:rerun-if-changed=src/text.rs");
    let profile: RawProfile = read("content/profile.toml");
    let projects: RawProjects = read("content/projects.toml");
    let ring: RawPolyring = read("content/polyring.toml");

    let mut sections = String::from("&[");
    for section in &profile.section {
        let (text, marks) = text::emphasis(section.text.trim());
        let mut linked = String::from("&[");
        for (word, occurrence) in marks {
            let link = profile
                .link
                .iter()
                .find(|link| link.label.trim() == word)
                .unwrap_or_else(|| panic!("content/profile.toml: no destination for *{word}*"));
            let url = link.url.trim();
            write!(
                linked,
                "Mark {{ word: {word:?}, occurrence: {occurrence}, url: {url:?} }},"
            )
            .unwrap();
        }
        linked.push(']');
        let title = section.title.trim();
        let text = text.trim();
        write!(
            sections,
            "Section {{ title: {title:?}, text: {text:?}, links: {linked} }},"
        )
        .unwrap();
    }
    sections.push(']');

    let mut project_list = String::from("&[");
    for project in &projects.project {
        let source = project.source.as_deref();
        let (name, summary, url) = (
            project.name.trim(),
            project.summary.trim(),
            project.url.trim(),
        );
        write!(
            project_list,
            "Project {{ name: {name:?}, summary: {summary:?}, url: {url:?}, source: {source:?} }},"
        )
        .unwrap();
    }
    project_list.push(']');

    let code = format!(
        "pub static PROFILE: Profile = Profile {{ eyebrow: {:?}, \
         description: {:?}, about: {:?}, sections: {sections}, \
         links: {}, contacts: {}, projects: {project_list} }};\n\
         pub static POLYRING: Polyring = Polyring {{ hub: {:?}, previous: {:?}, next: {:?} }};\n",
        profile.eyebrow.trim().to_lowercase(),
        profile.description.trim().to_lowercase(),
        profile.about.trim().to_lowercase(),
        links(&profile.link),
        links(&profile.contact),
        ring.hub.trim(),
        ring.previous.trim(),
        ring.next.trim(),
    );
    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("content.rs");
    fs::write(out, code).expect("write content.rs");
}
