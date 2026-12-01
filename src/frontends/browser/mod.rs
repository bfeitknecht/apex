//! Browser frontend. Ratzilla draws the shared interface into WebGL2, with
//! Canvas 2D and DOM as fallbacks. Two extra canvases enlarge the colony and the
//! Unicode specimen beyond the character cells.

mod events;
mod keyboard;
mod pointer;
mod surfaces;
mod touch;
mod wheel;

use std::cell::RefCell;
use std::io;
use std::rc::Rc;

use ratzilla::ratatui::{backend::Backend, Terminal};
use ratzilla::{CanvasBackend, CellSized, DomBackend, WebEventHandler, WebGl2Backend, WebRenderer};

use crate::app::{App, FontStatus};
use crate::visuals::Unicode;
use crate::{ui, View};

use surfaces::{FontCache, GlyphSurface, LichenSurface, TextMirror, Viewport};

/// The application state shared with the event listeners.
type Shared = Rc<RefCell<App>>;

/// Pixels per character cell stay above this so the grid stays legible.
const MIN_CELL_SIZE: usize = 2;

/// Viewport area in pixels that one cell should cover.
const CELL_AREA: f64 = 500_000.0;

/// Open `url` in the way the visitor expects.
///
/// Call this only after the `App` borrow ends. Firefox dispatches events (for
/// example `mouseleave`) synchronously inside `window.open`. A listener that
/// borrows the state then panics, and the stuck borrow stops hover, wheel and
/// drawing until a reload.
fn open(url: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    // Mail and the static version of this site replace the dynamic one in this tab.
    if url.starts_with("mailto:") || url == crate::content::STATIC_URL {
        let _ = window.open_with_url_and_target(url, "_self");
    } else {
        let _ = window.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer");
    }
}

/// Install the panic hook, load the UI font, then start the renderer.
pub fn start() {
    console_error_panic_hook::set_once();
    wasm_bindgen_futures::spawn_local(async {
        if let Some(document) = web_sys::window().and_then(|window| window.document()) {
            let _ =
                wasm_bindgen_futures::JsFuture::from(document.fonts().load("16px 'Commit Mono'"))
                    .await;
        }
        if let Err(error) = initialize() {
            web_sys::console::error_1(&error.to_string().into());
        }
    });
}

/// Prefer WebGL2, then Canvas 2D, then the DOM backend.
fn initialize() -> io::Result<()> {
    use ratzilla::backend::webgl2::{FontAtlasConfig, WebGl2BackendOptions};

    let options = WebGl2BackendOptions::new()
        .disable_auto_css_resize()
        .font_atlas_config(FontAtlasConfig::dynamic(
            &["Commit Mono", "monospace"],
            16.0,
        ));
    if let Ok(backend) = WebGl2Backend::new_with_options(options) {
        return run(backend);
    }
    if let Ok(backend) = CanvasBackend::new() {
        return run(backend);
    }
    run(DomBackend::new()?)
}

fn run<B>(backend: B) -> io::Result<()>
where
    B: Backend<Error = io::Error> + WebEventHandler + CellSized + 'static,
{
    let window = web_sys::window().expect("window");
    let document = window.document().expect("document");

    let state: Shared = Rc::new(RefCell::new(App::new()));
    let mut terminal = Terminal::new(backend)?;
    let (cell_width, cell_height) = terminal.backend().cell_size_css_px();
    surfaces::set_cell_size(cell_width as f64, cell_height as f64);
    pointer::install(&mut terminal, &document, &state);
    keyboard::install(&window, &state)?;
    wheel::install(&window, &state);
    touch::install(&window, &state);
    pointer::focus_canvas(&document);

    let colony_surface = LichenSurface::new(&document);
    let mut glyph_surface = GlyphSurface::new(&document);
    let mut mirror = TextMirror::new(&document);
    let fonts = FontCache::default();
    let mut held_glyph: Option<char> = None;
    let mut last_frame = 0.0;

    terminal.draw_web(move |frame| {
        let mut app = state.borrow_mut();
        let area = frame.area();
        app.resize(area.width, area.height);

        let viewport = Viewport::current();
        let cell_size = ((viewport.width * viewport.height / CELL_AREA).sqrt().ceil() as usize)
            .max(MIN_CELL_SIZE);
        let columns = (viewport.width / cell_size as f64).ceil() as usize;
        let rows = (viewport.height / cell_size as f64).ceil() as usize;

        let now = js_sys::Date::now();
        let elapsed = if last_frame == 0.0 {
            0
        } else {
            (now - last_frame).max(0.0) as u64
        };
        last_frame = now;

        if app.view == View::Lichen {
            app.lichen.resize(columns, rows);
        }
        app.tick(elapsed);

        // Without a specimen, the Unicode view falls back to the hidden menu for
        // one frame. The code restores the real view before the frame ends, so the
        // state does not stay behind.
        let real_view = app.view;
        let font_status = fonts.status(&app);
        let status = settle_specimen(&mut app, font_status, &mut held_glyph);
        app.unicode_font_status = status;

        ui::draw(frame, &app);

        mirror.set_visible(app.view != View::Lichen || app.help);
        mirror.sync(frame, viewport);

        glyph_surface.set_visible(app.view == View::Unicode && !app.help);
        if let Some(unicode) = app.unicode.as_ref() {
            glyph_surface.paint(unicode, status, area, viewport);
        }
        if let Some(unicode) = app.unicode.as_mut() {
            unicode.pin_glyph(None);
        }

        app.view = real_view;

        colony_surface.set_visible(app.view == View::Lichen && !app.help);
        if app.view == View::Lichen {
            colony_surface.paint(&app.lichen, columns, rows, cell_size);
        }
    });
    Ok(())
}

/// Keep the last loaded specimen on screen while its replacement's font loads.
///
/// If there is no previous specimen, the browser shows the hidden menu for that
/// frame and not an empty canvas.
fn settle_specimen(app: &mut App, status: FontStatus, held: &mut Option<char>) -> FontStatus {
    if app.view != View::Unicode || app.help {
        return status;
    }
    match status {
        FontStatus::Ready => {
            *held = app.unicode.as_ref().map(Unicode::glyph);
            FontStatus::Ready
        }
        FontStatus::Loading => match *held {
            Some(glyph) => {
                if let Some(unicode) = app.unicode.as_mut() {
                    unicode.pin_glyph(Some(glyph));
                }
                FontStatus::Ready
            }
            None => {
                app.view = View::Visuals;
                FontStatus::Loading
            }
        },
        other => other,
    }
}
