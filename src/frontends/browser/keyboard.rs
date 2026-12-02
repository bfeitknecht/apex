//! Keys, captured on the window: the canvas loses the focus too easily.

use std::io;

use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, Window};

use super::events::listen;
use super::{open, Shared};
use crate::app::Command;

/// Character keys of the application. The browser keeps all other keys.
const APPLICATION_KEYS: &str = "123456789hjkl nNgGr-+=0?";

pub(super) fn install(window: &Window, state: &Shared) -> io::Result<()> {
    let state = state.clone();
    let added = listen(window, "keydown", move |event: KeyboardEvent| {
        if event.ctrl_key() || event.meta_key() || event.alt_key() || is_typing(&event) {
            return;
        }
        let Some(command) = decode(&event.key(), event.shift_key()) else {
            return;
        };
        let url = state.borrow_mut().apply(command);
        event.prevent_default();
        if let Some(url) = url {
            open(url);
        }
    });
    if added {
        Ok(())
    } else {
        Err(io::Error::other("could not register the keyboard handler"))
    }
}

/// Whether the key goes into a form field.
fn is_typing(event: &KeyboardEvent) -> bool {
    let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    target.is_some_and(|target| {
        matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
            || target.has_attribute("contenteditable")
    })
}

fn decode(key: &str, shift: bool) -> Option<Command> {
    Some(match key {
        "Escape" => Command::Back,
        "Enter" => Command::Activate,
        "Tab" if shift => Command::FocusPrevious,
        "Tab" => Command::FocusNext,
        "ArrowLeft" => Command::SectionPrevious,
        "ArrowRight" => Command::SectionNext,
        "ArrowUp" => Command::LineUp,
        "ArrowDown" => Command::LineDown,
        "PageUp" => Command::PageUp,
        "PageDown" => Command::PageDown,
        "Home" => Command::Top,
        "End" => Command::Bottom,
        _ => {
            let mut characters = key.chars();
            let character = characters.next()?;
            let single = characters.next().is_none();
            if !single || !APPLICATION_KEYS.contains(character) {
                return None;
            }
            Command::Key(character)
        }
    })
}
