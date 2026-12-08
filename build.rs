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
    name: String,
    email: String,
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
        write!(out, "Link {{ label: {label:?}, url: {url:?} }},").unwrap();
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
            // A marked word links to the destination of that name.
            if let Some(link) = profile.link.iter().find(|link| link.label == word) {
                let url = link.url.trim();
                write!(
                    linked,
                    "Mark {{ word: {word:?}, occurrence: {occurrence}, url: {url:?} }},"
                )
                .unwrap();
            }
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
        let (name, summary, url) = (
            project.name.trim(),
            project.summary.trim(),
            project.url.trim(),
        );
        write!(
            project_list,
            "Project {{ name: {name:?}, summary: {summary:?}, url: {url:?} }},"
        )
        .unwrap();
    }
    project_list.push(']');

    let about = profile.about.trim();
    let code = format!(
        "static PROFILE: Profile = Profile {{ name: {:?}, email: {:?}, eyebrow: {:?}, \
         description: {:?}, about: {:?}, about_terminal: {:?}, sections: {sections}, \
         links: {}, contacts: {}, projects: {project_list} }};\n\
         static POLYRING: Polyring = Polyring {{ hub: {:?}, previous: {:?}, next: {:?} }};\n",
        profile.name.trim(),
        profile.email.trim(),
        profile.eyebrow.trim(),
        profile.description.trim(),
        about,
        about.to_lowercase(),
        links(&profile.link),
        links(&profile.contact),
        ring.hub.trim(),
        ring.previous.trim(),
        ring.next.trim(),
    );
    let out = Path::new(&env::var("OUT_DIR").expect("cargo sets OUT_DIR")).join("content.rs");
    fs::write(out, code).expect("write content.rs");
}
