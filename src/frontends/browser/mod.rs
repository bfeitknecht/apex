//! Browser frontend. It draws the shared interface on a Canvas 2D, one glyph
//! per cell. A transparent text layer mirrors the cells for selection and
//! find, and a second canvas shows the colony as pixels.
//!
//! `?verbose` in the URL writes what happens to the console.

use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use ratatui::backend::TestBackend;
use ratatui::Terminal;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::JsCast;
use web_sys::{AddEventListenerOptions, Document, EventTarget, HtmlCanvasElement};

use crate::app::App;
use crate::{ui, View};

thread_local! {
    static VERBOSE: Cell<bool> = const { Cell::new(false) };
}

/// Write to the console when the URL has `?verbose`.
macro_rules! log {
    ($($arg:tt)*) => {
        if $crate::frontends::browser::verbose() {
            web_sys::console::log_1(&format!("apex: {}", format_args!($($arg)*)).into());
        }
    };
}

mod input;
mod lichen;
mod mirror;
mod painter;

use lichen::LichenSurface;
use mirror::TextMirror;
use painter::{Metrics, Painter};

pub(crate) fn verbose() -> bool {
    VERBOSE.with(Cell::get)
}

fn error(message: &str) {
    web_sys::console::error_1(&format!("apex: {message}").into());
}

/// Pixels per lichen cell stay above this so the colony stays legible.
const MIN_LICHEN_CELL: usize = 2;

/// Viewport area in pixels that one lichen cell should cover.
const LICHEN_CELL_AREA: f64 = 500_000.0;

/// The range of the text size, as a factor of [`painter::BASE_FONT`].
const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;

/// The `localStorage` key of the text size.
const ZOOM_KEY: &str = "apex-zoom";

/// The state that the event listeners share with the frame loop.
pub(crate) struct Browser {
    pub app: App,
    pub metrics: Metrics,
    /// The text size, as a factor of [`painter::BASE_FONT`]. The app owns it:
    /// browser zoom in Safari and pinch zoom blur the canvas.
    pub zoom: f64,
    /// Rows the page has moved past `app.scroll_offset`, in `0.0..1.0`. Only
    /// touch scrolls by pixels; every other input resets it.
    pub fraction: f64,
    /// The glide after a touch, in pixels per millisecond. Zero settles the
    /// page on a whole row.
    pub glide: Option<f64>,
}

type Shared = Rc<RefCell<Browser>>;

impl Browser {
    /// The font size in whole CSS pixels.
    fn font(&self) -> f64 {
        (painter::BASE_FONT * self.zoom).round()
    }

    /// Set the text size. `zoom` is clamped to its range.
    pub fn set_zoom(&mut self, zoom: f64) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

    /// Whether the page scrolls by pixels in the current view.
    fn smooth(&self) -> bool {
        matches!(self.app.view, View::Portfolio(_)) && !self.app.help
    }

    /// The pixels the body rows move up.
    fn offset(&self) -> f64 {
        if self.smooth() {
            self.metrics.snap(self.fraction * self.metrics.height)
        } else {
            0.0
        }
    }

    /// The cell under the CSS pixel `(x, y)`.
    pub fn cell_at(&self, x: f64, y: f64) -> (usize, usize) {
        let body = (ui::BODY_Y as f64) * self.metrics.height;
        let y = if y >= body { y + self.offset() } else { y };
        (
            (x.max(0.0) / self.metrics.width) as usize,
            (y.max(0.0) / self.metrics.height) as usize,
        )
    }

    /// Run a key command. Returns the URL to open.
    pub fn command(&mut self, command: crate::app::Command) -> Option<&'static str> {
        self.stop();
        let before = self.app.view;
        let url = self.app.apply(command);
        log!("{command:?}: {before:?} -> {:?}", self.app.view);
        url
    }

    /// Scroll by whole rows, as a wheel or a key does.
    pub fn navigate(&mut self, rows: i32) {
        self.stop();
        self.app.navigate(rows);
    }

    /// Click the CSS pixel `(x, y)`. Returns the URL to open.
    pub fn click(&mut self, x: f64, y: f64) -> Option<&'static str> {
        let (column, row) = self.cell_at(x, y);
        self.stop();
        let url = self.app.click(column, row);
        log!("click {column},{row}: {:?}, {url:?}", self.app.view);
        url
    }

    /// Stop the glide and go to a whole row.
    fn stop(&mut self) {
        self.fraction = 0.0;
        self.glide = None;
    }

    /// The current scroll position and its largest value.
    fn scroll(&self) -> (usize, usize) {
        let app = &self.app;
        match app.view {
            View::Portfolio(_) => (
                app.scroll_offset,
                ui::portfolio_page(app.width, app.height).max_scroll(),
            ),
            View::Document(document) => (
                app.document_scroll,
                ui::document_max_scroll(document, app.width, app.height),
            ),
            View::Lichen => (0, 0),
        }
    }

    /// Move the page by `pixels`. Returns `false` when it did not move.
    pub fn scroll_pixels(&mut self, pixels: f64) -> bool {
        if self.app.help {
            return false;
        }
        let target = self.fraction + pixels / self.metrics.height;
        let whole = target.floor();
        let (before, _) = self.scroll();
        let before_fraction = self.fraction;
        self.app.clear_hover();
        if whole != 0.0 {
            self.app.navigate(whole as i32);
        }
        let (after, max) = self.scroll();
        let clamped = after as f64 != before as f64 + whole;
        self.fraction = if clamped || after == max {
            0.0
        } else {
            target - whole
        };
        if self.app.view == View::Lichen {
            // Each row zooms the colony once. The rest carries over.
            return whole != 0.0;
        }
        after != before || self.fraction != before_fraction
    }

    /// Bring the page a step closer to a whole row. Returns `false` once it is there.
    pub fn settle(&mut self) -> bool {
        if !self.smooth() || self.fraction == 0.0 {
            self.fraction = 0.0;
            return false;
        }
        let distance = self.fraction.round() - self.fraction;
        if distance.abs() * self.metrics.height < 0.5 {
            if self.fraction.round() == 1.0 {
                self.app.navigate(1);
            }
            self.fraction = 0.0;
            return false;
        }
        self.scroll_pixels(distance * self.metrics.height * 0.3)
    }
}

/// Open `url` in the way the visitor expects.
///
/// Call this only after the state borrow ends. Firefox dispatches events (for
/// example `mouseleave`) synchronously inside `window.open`.
fn open(url: &str) {
    let Some(window) = web_sys::window() else {
        return;
    };
    log!("open {url}");
    // Mail and the static version of this site replace the dynamic one in this tab.
    let opened = if url.starts_with("mailto:") || url == crate::content::STATIC_URL {
        window.open_with_url_and_target(url, "_self")
    } else {
        window.open_with_url_and_target_and_features(url, "_blank", "noopener,noreferrer")
    };
    if opened.is_err() {
        error(&format!("could not open {url}"));
    }
}

/// Call `handler` for every `name` event on `target`. `passive: false` lets the
/// handler call `prevent_default` on touch and wheel events.
fn listen<E>(target: &EventTarget, name: &str, passive: bool, handler: impl FnMut(E) + 'static)
where
    E: FromWasmAbi + 'static,
{
    let options = AddEventListenerOptions::new();
    options.set_passive(passive);
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let added = target.add_event_listener_with_callback_and_add_event_listener_options(
        name,
        closure.as_ref().unchecked_ref(),
        &options,
    );
    if added.is_err() {
        error(&format!("could not listen to {name}"));
    }
    // The listener lives as long as the page.
    closure.forget();
}

/// The viewport in CSS pixels.
fn viewport() -> (f64, f64) {
    let window = web_sys::window().expect("a browser has a window");
    let size = |value: Result<wasm_bindgen::JsValue, _>| {
        value.ok().and_then(|v| v.as_f64()).unwrap_or(1.0).max(1.0)
    };
    (size(window.inner_width()), size(window.inner_height()))
}

/// Install the panic hook, load the font, then start the frame loop.
pub fn start() {
    console_error_panic_hook::set_once();
    let window = web_sys::window().expect("a browser has a window");
    let search = window.location().search().unwrap_or_default();
    let verbose = search
        .trim_start_matches('?')
        .split('&')
        .any(|part| part == "verbose" || part.starts_with("verbose="));
    VERBOSE.with(|cell| cell.set(verbose));
    wasm_bindgen_futures::spawn_local(async move {
        let Some(document) = window.document() else {
            return error("no document");
        };
        let font = wasm_bindgen_futures::JsFuture::from(document.fonts().load(painter::FONT)).await;
        let faces = font.map(|faces| js_sys::Array::from(&faces).length());
        log!("font: {faces:?} faces loaded");
        if let Err(message) = run(&document) {
            error(&message);
        }
    });
}

fn run(document: &Document) -> Result<(), String> {
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("grid")
        .and_then(|element| element.dyn_into().ok())
        .ok_or("no #grid canvas")?;
    let storage = web_sys::window().and_then(|window| window.local_storage().ok().flatten());
    let zoom = storage
        .as_ref()
        .and_then(|storage| storage.get_item(ZOOM_KEY).ok().flatten())
        .and_then(|zoom| zoom.parse::<f64>().ok())
        .filter(|zoom| zoom.is_finite())
        .map_or(1.0, |zoom| zoom.clamp(MIN_ZOOM, MAX_ZOOM));
    let mut painter =
        Painter::new(canvas, (painter::BASE_FONT * zoom).round()).ok_or("no 2D context")?;
    let metrics = painter.metrics();
    log!("cell {metrics:?}, device pixel ratio {}", painter::ratio());

    let state: Shared = Rc::new(RefCell::new(Browser {
        app: App::new(),
        metrics,
        zoom,
        fraction: 0.0,
        glide: None,
    }));
    input::install(document, &state);

    let mut terminal =
        Terminal::new(TestBackend::new(1, 1)).map_err(|error| format!("terminal: {error}"))?;
    let lichen = LichenSurface::new(document);
    let light = web_sys::window()
        .and_then(|window| window.match_media("(prefers-color-scheme: light)").ok())
        .flatten();
    let mut mirror = TextMirror::new(document);
    let mut last_frame: Option<f64> = None;
    let mut grid = (0, 0);

    // The loop holds itself and runs as long as the page.
    let frame: FrameLoop = Rc::new(OnceCell::new());
    let next = frame.clone();
    let _ = frame.set(Closure::new(move |now: f64| {
        let elapsed = last_frame.map_or(0, |last| (now - last).max(0.0) as u64);
        last_frame = Some(now);
        // A listener holds the state: draw on the next frame.
        if let Ok(mut browser) = state.try_borrow_mut() {
            let browser = &mut *browser;
            let viewport = viewport();
            // Zoom and another display change the ratio: measure the cell again,
            // or the cells fall between device pixels and blur.
            let font = browser.font();
            if painter.metrics().ratio != painter::ratio() || painter.metrics().font != font {
                if painter.metrics().font != font {
                    if let Some(storage) = &storage {
                        let _ = storage.set_item(ZOOM_KEY, &browser.zoom.to_string());
                    }
                }
                painter.measure(font);
                browser.metrics = painter.metrics();
                log!("cell {:?}", browser.metrics);
            }
            let (columns, rows) = browser.metrics.grid(viewport);
            if (columns, rows) != grid {
                log!("grid {columns}x{rows} for {viewport:?}");
                grid = (columns, rows);
                browser.stop();
            }
            input::glide(browser, elapsed as f64);
            let app = &mut browser.app;
            app.resize(columns, rows);
            if app.view == View::Lichen {
                let size = ((viewport.0 * viewport.1 / LICHEN_CELL_AREA).sqrt().ceil() as usize)
                    .max(MIN_LICHEN_CELL);
                let (width, height) = (
                    (viewport.0 / size as f64).ceil() as usize,
                    (viewport.1 / size as f64).ceil() as usize,
                );
                app.lichen.resize(width, height);
                app.tick(elapsed);
                lichen.paint(&app.lichen, size);
            } else {
                app.tick(elapsed);
            }
            let colony = app.view == View::Lichen && !app.help;
            lichen.set_visible(colony);
            mirror.set_visible(!colony);

            // One row more than the app has: it shows below while the page moves.
            // At rest the strip below the last row stays empty.
            let moving = browser.smooth() && browser.fraction > 0.0;
            let height = rows + u16::from(moving);
            terminal.backend_mut().resize(columns, height);
            match terminal.draw(|frame| ui::draw(frame, &browser.app)) {
                Ok(_) => {
                    let buffer = terminal.backend().buffer();
                    let split = ui::BODY_Y as u16;
                    let light = light.as_ref().is_some_and(web_sys::MediaQueryList::matches);
                    painter.paint(buffer, viewport, split, browser.offset(), colony, light);
                    mirror.sync(buffer, rows, browser.metrics);
                }
                Err(draw) => error(&format!("draw: {draw}")),
            }
        }
        request_frame(&next);
    }));
    request_frame(&frame);
    Ok(())
}

type FrameLoop = Rc<OnceCell<Closure<dyn FnMut(f64)>>>;

/// Run the frame loop again on the next animation frame.
fn request_frame(frame: &FrameLoop) {
    if let (Some(window), Some(callback)) = (web_sys::window(), frame.get()) {
        if window
            .request_animation_frame(callback.as_ref().unchecked_ref())
            .is_err()
        {
            error("no animation frame");
        }
    }
}
