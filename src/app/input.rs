//! Keyboard input, after a frontend has decoded its own events.

use super::{App, Focus, View};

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
        if command != Command::Activate {
            self.logo_presses = 0;
        }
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
            '1'..='9' => self.select_section(key as usize - '1' as usize),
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

    fn visual_key(&mut self, key: char) {
        if self.view != View::Lichen {
            return;
        }
        let pacer = &mut self.lichen.pacer;
        match key {
            '+' | '=' => pacer.faster(),
            '-' => pacer.slower(),
            '0' => pacer.reset_speed(),
            ' ' => pacer.toggle_pause(),
            'r' => self.lichen.reset((self.seed)()),
            _ => {}
        }
    }

    fn go_to_top(&mut self) {
        match self.view {
            View::Portfolio(_) => {
                self.unfocus_link();
                self.set_scroll(0);
            }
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
