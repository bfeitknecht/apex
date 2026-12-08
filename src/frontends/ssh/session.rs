//! One visitor's terminal.

use std::io;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::{Terminal, TerminalOptions, Viewport};
use russh::server::Handle;
use russh::ChannelId;
use tokio::sync::mpsc;

use super::decoder::{Action, Decoder};
use crate::{ui, App, View};

const FRAME_INTERVAL: Duration = Duration::from_millis(10);

/// How long an escape byte may wait for the rest of its sequence.
const ESCAPE_TIMEOUT: Duration = Duration::from_millis(70);

/// Alternate screen, hidden cursor, cleared.
const ENTER: &[u8] = b"\x1b[?1049h\x1b[?25l\x1b[2J\x1b[H";
const LEAVE: &[u8] = b"\x1b[0m\x1b[?25h\x1b[?1049l";
/// Default colours, then a blank screen.
const CLEAR: &[u8] = b"\x1b[0m\x1b[2J";

pub type Size = (u16, u16);

pub enum Input {
    Bytes(Vec<u8>),
    Resize(Size),
}

/// Terminal bytes Ratatui renders into before they are sent to the client.
#[derive(Clone, Default)]
struct Output(Arc<Mutex<Vec<u8>>>);

impl io::Write for Output {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| io::Error::other("output lock poisoned"))?
            .extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Output {
    fn take(&self) -> io::Result<Vec<u8>> {
        let mut bytes = self
            .0
            .lock()
            .map_err(|_| io::Error::other("output lock poisoned"))?;
        Ok(std::mem::take(&mut *bytes))
    }
}

/// Drive a terminal until the visitor quits or disconnects.
pub async fn run(
    handle: Handle,
    channel: ChannelId,
    size: Size,
    input: mpsc::Receiver<Input>,
) -> io::Result<()> {
    let mut screen = Screen::new(size)?;
    send(&handle, channel, ENTER.to_vec()).await?;
    let result = event_loop(&handle, channel, &mut screen, input).await;
    let _ = handle.data(channel, LEAVE.to_vec()).await;
    let _ = handle.exit_status_request(channel, 0).await;
    let _ = handle.eof(channel).await;
    let _ = handle.close(channel).await;
    result
}

async fn event_loop(
    handle: &Handle,
    channel: ChannelId,
    screen: &mut Screen,
    mut input: mpsc::Receiver<Input>,
) -> io::Result<()> {
    let mut decoder = Decoder::default();
    let mut timer = tokio::time::interval(FRAME_INTERVAL);
    let mut last_input = Instant::now();
    let mut last_tick = Instant::now();
    let mut dirty = true;
    loop {
        let actions = tokio::select! {
            event = input.recv() => match event {
                Some(Input::Bytes(bytes)) => {
                    last_input = Instant::now();
                    dirty = true;
                    decoder.feed(&bytes)
                }
                Some(Input::Resize(size)) => {
                    screen.resize(size)?;
                    dirty = true;
                    Vec::new()
                }
                None => return Ok(()),
            },
            _ = timer.tick() => {
                let elapsed = last_tick.elapsed().as_millis() as u64;
                last_tick = Instant::now();
                dirty |= screen.app.tick(elapsed);
                if decoder.is_waiting() && last_input.elapsed() >= ESCAPE_TIMEOUT {
                    dirty = true;
                    decoder.flush()
                } else {
                    Vec::new()
                }
            }
        };
        for action in actions {
            match action {
                Action::Quit => return Ok(()),
                // A terminal shows the URL next to the link and does not open it.
                Action::Run(command) => {
                    let _ = screen.app.apply(command);
                }
            }
        }
        if dirty {
            let bytes = screen.render()?;
            if !bytes.is_empty() {
                send(handle, channel, bytes).await?;
            }
            dirty = false;
        }
    }
}

async fn send(handle: &Handle, channel: ChannelId, bytes: Vec<u8>) -> io::Result<()> {
    handle
        .data(channel, bytes)
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::BrokenPipe, "SSH client disconnected"))
}

/// A terminal with a fixed viewport that never asks the server's tty for its size.
fn terminal(output: &Output, size: Size) -> io::Result<Terminal<CrosstermBackend<Output>>> {
    Terminal::with_options(
        CrosstermBackend::new(output.clone()),
        TerminalOptions {
            viewport: Viewport::Fixed(Rect::new(0, 0, size.0, size.1)),
        },
    )
}

/// The app and the terminal it draws into.
struct Screen {
    app: App,
    size: Size,
    output: Output,
    terminal: Terminal<CrosstermBackend<Output>>,
}

impl Screen {
    fn new(size: Size) -> io::Result<Self> {
        let output = Output::default();
        Ok(Self {
            app: App::new(),
            size,
            terminal: terminal(&output, size)?,
            output,
        })
    }

    /// Replace the terminal with an empty one of the new size and clear the screen.
    /// `Terminal::resize` reads the size of the server's own tty and fails without one.
    /// The empty terminal has no previous frame, so the next render paints every cell.
    fn resize(&mut self, size: Size) -> io::Result<()> {
        self.size = size;
        self.terminal = terminal(&self.output, size)?;
        // Discard the cursor bytes that the old terminal writes when it is dropped.
        self.output.take()?;
        io::Write::write_all(&mut self.output, CLEAR)
    }

    /// The bytes that bring the client's terminal up to date.
    fn render(&mut self) -> io::Result<Vec<u8>> {
        let (width, height) = self.size;
        self.app.resize(width, height);
        if self.app.view == View::Lichen {
            self.app.lichen.resize(width as usize, height as usize * 2);
        }
        let app = &self.app;
        self.terminal.draw(|frame| ui::draw(frame, app))?;
        self.output.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_screen_sends_only_what_changed() {
        let mut screen = Screen::new((80, 24)).unwrap();
        assert!(!screen.render().unwrap().is_empty());
        let idle = screen.render().unwrap().len();
        screen.app.apply(crate::app::Command::SectionNext);
        assert!(screen.render().unwrap().len() > idle);
    }

    #[test]
    fn a_resize_clears_and_repaints_in_every_view() {
        use crate::app::Command;
        use crate::content::Document;
        let views: [fn(&mut App); 6] = [
            |_| {},
            |app| app.key('G'),
            |app| {
                app.apply(Command::FocusNext);
                app.apply(Command::FocusNext);
            },
            |app| app.key('?'),
            |app| app.view = View::Document(Document::Pgp),
            |app| app.view = View::Lichen,
        ];
        let sizes = [
            (240, 120),
            (20, 8),
            (100, 30),
            (21, 119),
            (239, 9),
            (80, 24),
        ];
        for set_view in views {
            let mut screen = Screen::new((80, 24)).unwrap();
            set_view(&mut screen.app);
            screen.render().unwrap();
            for size in sizes {
                screen.resize(size).unwrap();
                let bytes = screen.render().unwrap();
                assert!(
                    bytes.starts_with(CLEAR),
                    "no clear after resize to {size:?}"
                );
                assert!(
                    bytes.len() > CLEAR.len(),
                    "no repaint after resize to {size:?}"
                );
            }
        }
    }
}
