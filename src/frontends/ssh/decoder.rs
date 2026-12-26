//! Terminal input bytes into commands.

use crate::app::Command;

const ESCAPE: u8 = 27;
const CTRL_C: u8 = 3;

/// An unfinished escape sequence longer than this is dropped.
const MAX_PENDING: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Run(Command),
    Quit,
}

/// Splits a byte stream into actions. A sequence may span several packets.
#[derive(Default)]
pub struct Decoder {
    pending: Vec<u8>,
}

/// The result of reading the front of the buffer.
enum Token {
    /// Bytes to consume, and what they mean.
    Complete(usize, Option<Action>),
    /// The rest of an escape sequence has not arrived.
    Partial,
}

impl Decoder {
    pub fn is_waiting(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Action> {
        self.pending.extend_from_slice(bytes);
        self.drain(false)
    }

    /// Resolve a held-back escape byte: no more input followed it.
    pub fn flush(&mut self) -> Vec<Action> {
        self.drain(true)
    }

    fn drain(&mut self, flush: bool) -> Vec<Action> {
        let mut actions = Vec::new();
        let mut cursor = 0;
        while cursor < self.pending.len() {
            let Token::Complete(length, action) = token(&self.pending[cursor..], flush) else {
                break;
            };
            cursor += length;
            actions.extend(action);
            if action == Some(Action::Quit) {
                cursor = self.pending.len();
            }
        }
        self.pending.drain(..cursor);
        if self.pending.len() > MAX_PENDING {
            self.pending.clear();
        }
        actions
    }
}

/// Read one token from the front of `bytes`, which is not empty.
fn token(bytes: &[u8], flush: bool) -> Token {
    if bytes[0] != ESCAPE {
        return Token::Complete(1, plain(bytes[0]));
    }
    let back = Some(Action::Run(Command::Back));
    match bytes.get(1) {
        None if flush => Token::Complete(1, back),
        None => Token::Partial,
        Some(b'[' | b'O') => {
            let body = &bytes[2..];
            match body.iter().position(|byte| (0x40..=0x7e).contains(byte)) {
                Some(end) => Token::Complete(end + 3, cursor_key(&body[..=end])),
                None if flush => Token::Complete(bytes.len(), None),
                None => Token::Partial,
            }
        }
        Some(_) => Token::Complete(1, back),
    }
}

fn cursor_key(sequence: &[u8]) -> Option<Action> {
    let command = match sequence {
        b"A" => Command::LineUp,
        b"B" => Command::LineDown,
        b"C" => Command::SectionNext,
        b"D" => Command::SectionPrevious,
        b"Z" => Command::FocusPrevious,
        b"H" | b"1~" | b"7~" => Command::Top,
        b"F" | b"4~" | b"8~" => Command::Bottom,
        b"5~" => Command::PageUp,
        b"6~" => Command::PageDown,
        _ => return None,
    };
    Some(Action::Run(command))
}

fn plain(byte: u8) -> Option<Action> {
    let command = match byte {
        b'q' | CTRL_C => return Some(Action::Quit),
        b'\t' => Command::FocusNext,
        b'\r' | b'\n' => Command::Activate,
        32..=126 => Command::Key(byte as char),
        _ => return None,
    };
    Some(Action::Run(command))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(commands: &[Command]) -> Vec<Action> {
        commands.iter().copied().map(Action::Run).collect()
    }

    #[test]
    fn a_sequence_may_span_packets() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(&[ESCAPE]).is_empty());
        assert!(decoder.feed(b"[").is_empty());
        assert_eq!(
            decoder.feed(b"Cjg"),
            run(&[Command::SectionNext, Command::Key('j'), Command::Key('g')])
        );
        assert!(!decoder.is_waiting());
    }

    #[test]
    fn quit_drops_the_input_after_it() {
        for quit in [b"jq1".as_slice(), b"j\x031"] {
            let mut decoder = Decoder::default();
            assert_eq!(
                decoder.feed(quit),
                [Action::Run(Command::Key('j')), Action::Quit]
            );
            assert!(!decoder.is_waiting());
        }
    }

    #[test]
    fn a_lone_escape_waits_for_the_flush() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(&[ESCAPE]).is_empty());
        assert!(decoder.is_waiting());
        assert_eq!(decoder.flush(), run(&[Command::Back]));
        assert!(!decoder.is_waiting());
    }

    #[test]
    fn an_escape_before_another_key_is_back() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b"\x1bj"),
            run(&[Command::Back, Command::Key('j')])
        );
    }

    #[test]
    fn modified_and_unknown_sequences_do_nothing() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"\x1b[1;5C\x1b[200~\x00\xc3\xa9").is_empty());
        assert!(!decoder.is_waiting());
    }

    #[test]
    fn page_keys_can_span_packets() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"\x1b[5").is_empty());
        assert_eq!(
            decoder.feed(b"~\x1b[6~\x1bOH\x1b[4~"),
            run(&[
                Command::PageUp,
                Command::PageDown,
                Command::Top,
                Command::Bottom
            ])
        );
    }

    #[test]
    fn an_endless_sequence_is_dropped() {
        let mut decoder = Decoder::default();
        assert!(decoder.feed(b"\x1b[1111111111111111").is_empty());
        assert!(!decoder.is_waiting());
    }

    #[test]
    fn every_terminal_key_has_a_command() {
        let mut decoder = Decoder::default();
        assert_eq!(
            decoder.feed(b"\x1bOA\x1b[B\x1b[D\x1b[Z\t\r\n "),
            run(&[
                Command::LineUp,
                Command::LineDown,
                Command::SectionPrevious,
                Command::FocusPrevious,
                Command::FocusNext,
                Command::Activate,
                Command::Activate,
                Command::Key(' '),
            ])
        );
    }
}
