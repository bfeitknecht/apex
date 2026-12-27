use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use ratatui::{buffer::Buffer, layout::Rect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::JsCast;
use web_sys::{AddEventListenerOptions, Document, Element, EventTarget, HtmlCanvasElement};

use crate::app::App;
use crate::{ui, View};

thread_local! {
    static VERBOSE: Cell<bool> = const { Cell::new(false) };
}

macro_rules! log {
    ($($arg:tt)*) => {
        if $crate::frontends::browser::VERBOSE.with(std::cell::Cell::get) {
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

fn error(message: &str) {
    web_sys::console::error_1(&format!("apex: {message}").into());
}

const MIN_ZOOM: f64 = 0.5;
const MAX_ZOOM: f64 = 4.0;

struct Browser {
    app: App,
    metrics: Metrics,
    dirty: bool,
    /// Desktop text size as a factor of [`painter::BASE_FONT`].
    zoom: f64,
    /// Rows the page has moved past `app.scroll_offset`, in `0.0..1.0`. Only
    /// touch scrolls by pixels; every other input resets it.
    fraction: f64,
    /// The glide after a touch, in pixels per millisecond. Zero settles the
    /// page on a whole row.
    glide: Option<f64>,
}

type Shared = Rc<RefCell<Browser>>;

impl Browser {
    fn font(&self) -> f64 {
        (painter::BASE_FONT * self.zoom).round()
    }

    pub fn set_zoom(&mut self, zoom: f64) {
        if zoom.is_finite() {
            self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        }
    }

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

    /// Move the page by `pixels`. Returns `false` when it did not move.
    pub fn scroll_pixels(&mut self, pixels: f64) -> bool {
        if self.app.help {
            return false;
        }
        self.dirty = true;
        let target = self.fraction + pixels / self.metrics.height;
        let whole = target.floor();
        let before = self.app.scroll_offset;
        let before_fraction = self.fraction;
        self.app.clear_hover();
        if whole != 0.0 {
            self.app.navigate(whole as i32);
        }
        let after = self.app.scroll_offset;
        let clamped = after as f64 != before as f64 + whole;
        self.fraction = if clamped || after == self.app.page().max_scroll() {
            0.0
        } else {
            target - whole
        };
        if self.app.view == View::Lichen {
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

/// The layout size in CSS pixels. Safari changes `innerWidth` during a pinch,
/// which would wrap the text again.
fn size(element: &Element) -> (f64, f64) {
    let pixels = |length: i32| f64::from(length.max(1));
    (
        pixels(element.client_width()),
        pixels(element.client_height()),
    )
}

// boot.js waits for the font before it starts the module.
pub fn start() {
    console_error_panic_hook::set_once();
    let window = web_sys::window().expect("a browser has a window");
    let search = window.location().search().unwrap_or_default();
    let verbose = search
        .trim_start_matches('?')
        .split('&')
        .any(|part| part == "verbose" || part.starts_with("verbose="));
    VERBOSE.with(|cell| cell.set(verbose));
    let document = window.document().expect("a browser has a document");
    // Reject module startup so boot.js keeps the static page.
    run(&document).unwrap_or_else(|message| wasm_bindgen::throw_str(&message));
}

fn run(document: &Document) -> Result<(), String> {
    let canvas: HtmlCanvasElement = document
        .get_element_by_id("grid")
        .and_then(|element| element.dyn_into().ok())
        .ok_or("no #grid canvas")?;
    let shell = document
        .get_element_by_id("dynamic-shell")
        .ok_or("no #dynamic-shell")?;
    let surface = canvas.clone();
    let mut painter = Painter::new(canvas, painter::BASE_FONT).ok_or("no 2D context")?;
    let metrics = painter.metrics();
    log!("cell {metrics:?}, device pixel ratio {}", painter::ratio());

    let state: Shared = Rc::new(RefCell::new(Browser {
        app: App::new(),
        metrics,
        dirty: true,
        zoom: 1.0,
        fraction: 0.0,
        glide: None,
    }));
    input::install(document, &state);

    let mut buffer = Buffer::empty(Rect::default());
    let lichen = LichenSurface::new(document);
    let media = |query| {
        web_sys::window()
            .and_then(|window| window.match_media(query).ok())
            .flatten()
    };
    let light = media("(prefers-color-scheme: light)");
    let coarse = media("(pointer: coarse)");
    let mut mirror = TextMirror::new(document);
    let mut last_frame: Option<f64> = None;
    let mut last_grid = (0, 0);
    let mut last_display = None;

    // The loop holds itself and runs as long as the page.
    let frame: FrameLoop = Rc::new(OnceCell::new());
    let next = frame.clone();
    let _ = frame.set(Closure::new(move |now: f64| {
        let elapsed = last_frame.map_or(0, |last| (now - last).max(0.0) as u64);
        last_frame = Some(now);
        // A listener holds the state: draw on the next frame.
        if let Ok(mut browser) = state.try_borrow_mut() {
            let browser = &mut *browser;
            let viewport = size(&surface);
            // Zoom and another display change the ratio: measure the cell again,
            // or the cells fall between device pixels and blur.
            let font = browser.font();
            if painter.metrics().ratio != painter::ratio() || painter.metrics().font != font {
                painter.measure(font);
                browser.metrics = painter.metrics();
                log!("cell {:?}", browser.metrics);
            }
            let (columns, rows) = browser.metrics.grid(size(&shell));
            if (columns, rows) != last_grid {
                log!("grid {columns}x{rows} on {viewport:?}");
                last_grid = (columns, rows);
                browser.stop();
                browser.app.resize(columns, rows);
            }
            browser.dirty |= browser.glide.is_some();
            input::glide(browser, elapsed as f64);
            let light = light.as_ref().is_some_and(web_sys::MediaQueryList::matches);
            let display = (viewport, browser.metrics, light);
            let changed = std::mem::take(&mut browser.dirty) || last_display != Some(display);
            last_display = Some(display);
            let app = &mut browser.app;
            let colony = app.view == View::Lichen && !app.help;
            if changed {
                lichen.set_visible(colony);
                mirror.set_visible(!colony);
            }
            if app.view == View::Lichen {
                let cell = lichen.resize(&mut app.lichen, viewport);
                let advanced = app.tick(elapsed);
                if colony && (advanced || changed) {
                    lichen.paint(&app.lichen, cell);
                }
            } else {
                app.tick(elapsed);
            }
            if changed && !colony {
                // On a phone the body continues below the grid, behind the toolbar.
                let coarse = coarse
                    .as_ref()
                    .is_some_and(web_sys::MediaQueryList::matches);
                let height = if browser.smooth() && (coarse || browser.fraction > 0.0) {
                    let visible = (viewport.1 + browser.offset()) / browser.metrics.height;
                    rows.max(visible.ceil() as u16)
                } else {
                    rows
                };
                buffer.resize(Rect::new(0, 0, columns, height));
                ui::draw(&mut buffer, &browser.app);
                painter.paint(&buffer, viewport, browser.offset(), light);
                mirror.sync(&buffer, rows, browser.metrics);
            }
        }
        request_frame(&next);
    }));
    request_frame(&frame);
    Ok(())
}

type FrameLoop = Rc<OnceCell<Closure<dyn FnMut(f64)>>>;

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
