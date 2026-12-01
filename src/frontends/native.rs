//! Native terminal frontend: crossterm events into the shared [`App`].

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, MouseEvent,
    MouseEventKind,
};
use ratatui::DefaultTerminal;

use crate::app::Command;
use crate::{ui, App};

/// Frame interval while nothing else is pending.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Run the portfolio in the current terminal until the visitor quits.
pub fn run() -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result = crossterm::execute!(io::stdout(), EnableMouseCapture).and_then(|()| {
        let result = event_loop(&mut terminal);
        let _ = crossterm::execute!(io::stdout(), DisableMouseCapture);
        result
    });
    ratatui::restore();
    result
}

fn event_loop(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App::new();
    let mut last_tick = Instant::now();
    loop {
        let size = terminal.size()?;
        app.resize(size.width, size.height);
        // Half blocks give the terminal two vertical pixels per cell.
        app.lichen
            .resize(size.width as usize, size.height as usize * 2);

        let elapsed = last_tick.elapsed().as_millis() as u64;
        if elapsed > 0 {
            app.tick(elapsed);
            last_tick = Instant::now();
        }
        terminal.draw(|frame| ui::draw(frame, &app))?;

        if !event::poll(POLL_INTERVAL)? {
            continue;
        }
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                if key.code == KeyCode::Char('q') {
                    return Ok(());
                }
                apply_key(&mut app, key.code);
            }
            Event::Mouse(mouse) => apply_mouse(&mut app, mouse),
            _ => {}
        }
    }
}

fn apply_key(app: &mut App, code: KeyCode) {
    app.clear_hover();
    let Some(command) = decode(code) else {
        return;
    };
    if matches!(command, Command::PageUp | Command::PageDown) {
        app.unfocus_nav();
    }
    // A terminal shows the URL next to the link and does not open it.
    let _ = app.apply(command);
}

fn decode(code: KeyCode) -> Option<Command> {
    Some(match code {
        KeyCode::Esc => Command::Back,
        KeyCode::Enter => Command::Activate,
        KeyCode::Tab => Command::FocusNext,
        KeyCode::BackTab => Command::FocusPrevious,
        KeyCode::Left => Command::SectionPrevious,
        KeyCode::Right => Command::SectionNext,
        KeyCode::Up => Command::LineUp,
        KeyCode::Down => Command::LineDown,
        KeyCode::PageUp => Command::PageUp,
        KeyCode::PageDown => Command::PageDown,
        KeyCode::Home => Command::Top,
        KeyCode::End => Command::Bottom,
        KeyCode::Char(character) => Command::Key(character),
        _ => return None,
    })
}

fn apply_mouse(app: &mut App, mouse: MouseEvent) {
    let (x, y) = (mouse.column as usize, mouse.row as usize);
    match mouse.kind {
        MouseEventKind::Moved => {
            app.hover(x, y);
        }
        MouseEventKind::ScrollDown => app.navigate(3),
        MouseEventKind::ScrollUp => app.navigate(-3),
        MouseEventKind::Down(_) => {
            let _ = app.click(x, y);
        }
        _ => {}
    }
}
