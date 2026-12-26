use super::{App, Focus, View};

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
        let second_g = command == Command::Key('g') && self.pending_g;
        self.pending_g = command == Command::Key('g') && !second_g && !self.help;
        if matches!(command, Command::Key(c) if !matches!(c, 'n' | 'N'))
            || matches!(
                command,
                Command::PageUp | Command::PageDown | Command::Top | Command::Bottom
            )
        {
            self.unfocus_nav();
        }
        match command {
            Command::Back => self.back(),
            Command::Key('?') => self.help = !self.help,
            _ if self.help => {}
            Command::Activate => return self.activate(),
            Command::FocusNext | Command::Key('n') => self.focus_link(false),
            Command::FocusPrevious | Command::Key('N') => self.focus_link(true),
            Command::SectionNext | Command::Key('l') => self.change_section(1),
            Command::SectionPrevious | Command::Key('h') => self.change_section(-1),
            Command::LineUp | Command::Key('k') => self.navigate(-1),
            Command::LineDown | Command::Key('j') => self.navigate(1),
            Command::PageUp | Command::Key('u') => self.navigate(-self.page_step()),
            Command::PageDown | Command::Key('d') => self.navigate(self.page_step()),
            Command::Top => self.go_to_top(),
            Command::Key('g') if second_g => self.go_to_top(),
            Command::Bottom | Command::Key('G') => self.go_to_bottom(),
            Command::Key(key @ '1'..='9') => self.select_section(key as usize - '1' as usize),
            Command::Key(key) => self.visual_key(key),
        }
        None
    }

    fn page_step(&self) -> i32 {
        (self.page.viewport / 2).max(1) as i32
    }

    #[cfg(test)]
    pub(crate) fn key(&mut self, key: char) {
        self.apply(Command::Key(key));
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
            'r' => self.lichen.reset(super::seed()),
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

    fn unfocus_nav(&mut self) {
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
