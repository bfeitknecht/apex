//! Keyboard input, after a frontend has decoded its own events.

use super::{App, Focus, View};
use crate::visuals::VISUALS;

/// Everything a key can mean. Every frontend decodes its events into this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Back,
    Activate,
    FocusNext,
    FocusPrevious,
    SectionNext,
    SectionPrevious,
    LineUp,
    LineDown,
    PageUp,
    PageDown,
    Top,
    Bottom,
    Key(char),
}

impl App {
    /// Run a command. Returns a URL when the visitor opened a link.
    pub fn apply(&mut self, command: Command) -> Option<&'static str> {
        self.clear_hover();
        match command {
            Command::Back => self.back(),
            Command::Activate => return self.activate(),
            Command::FocusNext => self.focus_link(false),
            Command::FocusPrevious => self.focus_link(true),
            Command::SectionNext => self.change_section(1),
            Command::SectionPrevious => self.change_section(-1),
            Command::LineUp => self.navigate(-1),
            Command::LineDown => self.navigate(1),
            Command::PageUp => self.navigate(-self.page_step()),
            Command::PageDown => self.navigate(self.page_step()),
            Command::Top => {
                self.key('g');
                self.key('g');
            }
            Command::Bottom => self.key('G'),
            Command::Key(key) => self.key(key),
        }
        None
    }

    fn page_step(&self) -> i32 {
        self.height.saturating_sub(4).max(1) as i32
    }

    /// Apply a character key.
    pub fn key(&mut self, key: char) {
        self.logo.reset();
        self.clear_hover();
        if !matches!(key, 'n' | 'N') {
            self.unfocus_nav();
        }
        if key == '?' {
            self.help = !self.help;
            self.pending_g = false;
            return;
        }
        if self.help {
            return;
        }
        let second_g = key == 'g' && self.pending_g;
        self.pending_g = key == 'g' && !second_g;
        match key {
            '1'..='9' => self.select_digit(key as usize - '1' as usize),
            'h' => self.change_section(-1),
            'l' => self.change_section(1),
            'j' => self.navigate(1),
            'k' => self.navigate(-1),
            'n' => self.focus_link(false),
            'N' => self.focus_link(true),
            'g' if second_g => self.go_to_top(),
            'G' => self.go_to_bottom(),
            _ => self.visual_key(key),
        }
    }

    /// Digits jump to sections and never open the hidden menu.
    fn select_digit(&mut self, index: usize) {
        if index < crate::ui::section_count() {
            self.select_section(index);
        }
    }

    fn visual_key(&mut self, key: char) {
        match self.view {
            View::Fractal => match key {
                '+' | '=' => self.fractal.zoom(1.5),
                '-' => self.fractal.zoom(1.0 / 1.5),
                'r' | '0' => self.fractal.reset(),
                _ => {}
            },
            View::Lichen => match key {
                '+' | '=' => self.lichen.pacer.faster(),
                '-' => self.lichen.pacer.slower(),
                '0' => self.lichen.pacer.reset_speed(),
                ' ' => self.lichen.pacer.toggle_pause(),
                'r' => self.lichen.reset((self.seed)()),
                _ => {}
            },
            View::Crash => match key {
                '+' | '=' => self.crash.pacer.faster(),
                '-' => self.crash.pacer.slower(),
                '0' => self.crash.pacer.reset_speed(),
                ' ' => self.crash.pacer.toggle_pause(),
                'r' => self.crash.reset(),
                _ => {}
            },
            View::Unicode if key == 'r' => {
                if let Some(unicode) = self.unicode.as_mut() {
                    unicode.shuffle();
                }
            }
            _ => {}
        }
    }

    fn go_to_top(&mut self) {
        match self.view {
            View::Portfolio(_) => {
                self.unfocus_link();
                self.set_scroll(0);
            }
            View::Visuals => self.menu = 0,
            View::Document(_) => self.document_scroll = 0,
            _ => {}
        }
    }

    fn go_to_bottom(&mut self) {
        match self.view {
            View::Portfolio(_) => {
                self.unfocus_link();
                self.set_scroll(usize::MAX);
            }
            View::Visuals => self.menu = VISUALS.len() - 1,
            View::Document(document) => {
                self.document_scroll = self.document_max_scroll(document);
            }
            _ => {}
        }
    }

    pub fn unfocus_nav(&mut self) {
        if matches!(self.focus, Some(Focus::Logo | Focus::Destination(_))) {
            self.focus = None;
        }
    }

    pub(super) fn unfocus_link(&mut self) {
        if matches!(self.focus, Some(Focus::Link(_))) {
            self.focus = None;
        }
    }
}
