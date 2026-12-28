use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

use ratatui::{buffer::Buffer, layout::Rect};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::JsCast;
use web_sys::{
    AddEventListenerOptions, Document, Element, EventTarget, HtmlCanvasElement, HtmlElement,
    ScrollBehavior, ScrollToOptions, VisualViewport,
};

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

/// A page that did not move for this long is at rest.
const REST_MS: f64 = 100.0;

/// The page goes to a whole row this long after a scroll ended. A finger that
/// comes back sooner goes on without a snap.
const SETTLE_MS: f64 = 150.0;

/// The same for a browser without the `scrollend` event.
const SETTLE_FALLBACK_MS: f64 = 1000.0;

/// The most glides after one touch, so that they always come to an end.
const SETTLE_TRIES: u8 = 3;

struct Browser {
    app: App,
    metrics: Metrics,
    dirty: bool,
    /// Desktop text size as a factor of [`painter::BASE_FONT`].
    zoom: f64,
    /// Rows from `app.scroll_offset` to the page position. Only the native scroll
    /// of a touch screen makes it other than zero.
    fraction: f64,
    /// The row that the app and the page agreed on, and the page position.
    /// `None` moves the page to the row of the app.
    followed: Option<(usize, f64)>,
    /// When the visitor last scrolled the page.
    scrolled_ms: f64,
    /// The direction of the last scroll.
    forward: bool,
    /// When [`Browser::settle`] may act. `None` while the page can still move.
    settle_at: Option<f64>,
    has_scrollend: bool,
    /// How often [`Browser::settle`] still tries to go to a whole row.
    settle_tries: u8,
    touching: bool,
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

    fn rail_height(&self) -> usize {
        let scroll = self.app.scroll_offset + self.fraction.ceil() as usize;
        self.app.page().rail_height(scroll)
    }

    /// The cell under the CSS pixel `(x, y)`.
    pub fn cell_at(&self, x: f64, y: f64) -> (usize, usize) {
        let column = (x.max(0.0) / self.metrics.width) as usize;
        // The rail and the header do not scroll.
        let header = ui::HEADER_ROWS as f64 * self.metrics.height;
        let y = if column < ui::RAIL_WIDTH || y < header {
            y
        } else {
            y + self.offset()
        };
        (column, (y.max(0.0) / self.metrics.height) as usize)
    }

    /// Go to the section in the fragment of the address, such as `#work`.
    fn open_fragment(&mut self) {
        let hash = web_sys::window().and_then(|window| window.location().hash().ok());
        let section = hash.and_then(|hash| ui::section_named(hash.trim_start_matches('#')));
        if let Some(section) = section {
            self.app.select_section(section);
            self.dirty = true;
        }
    }

    /// Run a key command. Returns the URL to open.
    pub fn command(&mut self, command: crate::app::Command) -> Option<&'static str> {
        let before = self.app.view;
        let url = self.app.apply(command);
        log!("{command:?}: {before:?} -> {:?}", self.app.view);
        url
    }

    /// Click the CSS pixel `(x, y)`. Returns the URL to open.
    pub fn click(&mut self, x: f64, y: f64) -> Option<&'static str> {
        let (column, row) = self.cell_at(x, y);
        let url = self.app.click(column, row);
        log!("click {column},{row}: {:?}, {url:?}", self.app.view);
        url
    }

    /// Keep the app and the native scroll position together.
    fn follow(&mut self, shell: &Element) {
        if !self.smooth() {
            return;
        }
        // Safari changes `scrollY` during a pinch, but not this position.
        let position = || -shell.get_bounding_client_rect().top();
        let height = self.metrics.height;
        let row = self.app.scroll_offset;
        match self.followed {
            Some((last, y)) if last == row => {
                let now = position();
                if (now - y).abs() < 0.01 {
                    return self.settle(now);
                }
                // A row counts as gone when it starts to go under the header, so that
                // the header changes in time. Browsers round the position by a pixel.
                let target = ((now - 1.0) / height).ceil().max(0.0) as usize;
                let target = target.min(self.app.page().max_scroll());
                let shown = |browser: &Self| {
                    let app = &browser.app;
                    let heading = app.page().heading_at(app.scroll_offset).to_string();
                    let nav = (app.nav_index(), app.focus, app.hovered);
                    (heading, nav, browser.rail_height())
                };
                let before = shown(self);
                self.app.navigate(target as i32 - row as i32);
                let rest = now - target as f64 * height;
                self.fraction = if now < 0.0 || rest.abs() <= 1.0 {
                    0.0
                } else {
                    rest / height
                };
                self.dirty |= before != shown(self);
                self.followed = Some((target, now));
                self.scrolled_ms = js_sys::Date::now();
                if (now - y).abs() >= 1.0 {
                    self.forward = now > y;
                }
            }
            _ => {
                if let Some(window) = web_sys::window() {
                    window.scroll_to_with_x_and_y(0.0, row as f64 * height);
                }
                self.fraction = 0.0;
                self.followed = Some((row, position()));
                self.scroll_ended();
                self.settle_tries = SETTLE_TRIES;
                self.dirty = true;
            }
        }
    }

    fn touch_started(&mut self) {
        self.touching = true;
        self.settle_at = None;
        self.settle_tries = SETTLE_TRIES;
    }

    /// The browser reports that a scroll ended, after its momentum. A position
    /// that does not change says nothing: iOS reports it late during a swipe.
    fn scroll_ended(&mut self) {
        self.settle_at = Some(js_sys::Date::now() + SETTLE_MS);
    }

    /// Glide to a whole row after the native scroll. CSS scroll snap would
    /// take the momentum away.
    fn settle(&mut self, position: f64) {
        let now = js_sys::Date::now();
        if !self.has_scrollend && now > self.scrolled_ms + SETTLE_FALLBACK_MS {
            self.settle_at.get_or_insert(now);
        }
        let due = self.settle_at.is_some_and(|at| at <= now);
        if self.settle_tries == 0 || self.touching || !due {
            return;
        }
        let Some(window) = web_sys::window() else {
            return;
        };
        if window.visual_viewport().is_some_and(|v| zoomed(&v)) {
            return;
        }
        // Go on in the direction of the swipe. Only a small rest goes back.
        let rows = position.max(0.0) / self.metrics.height;
        let row = match rows.fract() {
            rest if rest < 0.15 => rows.floor(),
            rest if rest > 0.85 || self.forward => rows.ceil(),
            _ => rows.floor(),
        };
        let target = row * self.metrics.height;
        if (target - position).abs() < 0.1 {
            self.settle_tries = 0;
            return;
        }
        let options = ScrollToOptions::new();
        options.set_top(target);
        options.set_behavior(ScrollBehavior::Smooth);
        window.scroll_to_with_scroll_to_options(&options);
        self.settle_tries -= 1;
        // Another try needs another `scrollend`: a timer would use an old position.
        self.settle_at = None;
    }
}

/// Whether the visitor zoomed in. Safari does not always report exactly 1.
fn zoomed(viewport: &VisualViewport) -> bool {
    viewport.scale() > 1.01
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
    let painter = |id: &str| {
        document
            .get_element_by_id(id)
            .and_then(|element| element.dyn_into::<HtmlCanvasElement>().ok())
            .and_then(Painter::new)
            .ok_or_else(|| format!("no #{id} canvas"))
    };
    let (page, overlay, rail) = (painter("grid")?, painter("overlay")?, painter("rail")?);
    let screen: HtmlElement = document
        .get_element_by_id("screen")
        .and_then(|element| element.dyn_into().ok())
        .ok_or("no #screen")?;
    let shell: HtmlElement = document
        .get_element_by_id("dynamic-shell")
        .and_then(|element| element.dyn_into().ok())
        .ok_or("no #dynamic-shell")?;
    let viewport = document
        .get_element_by_id("viewport")
        .ok_or("no #viewport")?;
    let metrics = painter::measure(painter::BASE_FONT);
    log!("cell {metrics:?}, device pixel ratio {}", painter::ratio());

    let state: Shared = Rc::new(RefCell::new(Browser {
        app: App::new(),
        metrics,
        dirty: true,
        zoom: 1.0,
        fraction: 0.0,
        followed: None,
        scrolled_ms: 0.0,
        forward: true,
        settle_at: None,
        has_scrollend: js_sys::Reflect::has(document, &"onscrollend".into()).unwrap_or(false),
        settle_tries: 0,
        touching: false,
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
    // Also in dynamic.css.
    let touch = media("(any-pointer: coarse)");
    let mut mirror = TextMirror::new(document);
    let mut last_frame: Option<f64> = None;
    let mut last_grid = (0, 0);
    let mut last_display = None;
    let mut last_length = None;
    let mut last_measured = None;
    let mut last_page = None;

    // The loop holds itself and runs as long as the page.
    let frame: FrameLoop = Rc::new(OnceCell::new());
    let next = frame.clone();
    let _ = frame.set(Closure::new(move |now: f64| {
        let elapsed = last_frame.map_or(0, |last| (now - last).max(0.0) as u64);
        last_frame = Some(now);
        // A listener holds the state: draw on the next frame.
        if let Ok(mut browser) = state.try_borrow_mut() {
            let browser = &mut *browser;
            let viewport = size(&viewport);
            // Zoom and another display change the ratio: measure the cell again,
            // or the cells fall between device pixels and blur.
            let touch = touch.as_ref().is_some_and(web_sys::MediaQueryList::matches);
            let measured = (painter::ratio(), browser.font(), touch);
            if last_measured != Some(measured) {
                last_measured = Some(measured);
                browser.metrics = painter::measure(browser.font());
                if touch {
                    // Safari rounds a scroll position to a whole pixel. A row of
                    // 17.67 px would leave a part of the next one in view.
                    browser.metrics.height = browser.metrics.height.ceil();
                }
                browser.followed = None;
                log!("cell {:?}", browser.metrics);
            }
            let (columns, rows) = browser.metrics.grid(viewport);
            if (columns, rows) != last_grid {
                log!("grid {columns}x{rows} on {viewport:?}");
                last_grid = (columns, rows);
                browser.followed = None;
                browser.app.resize(columns, rows);
            }
            browser.app.set_touch(touch);
            if last_display.is_none() {
                browser.open_fragment();
            }
            if touch {
                let length =
                    browser.app.page().max_scroll() as f64 * browser.metrics.height + viewport.1;
                if last_length != Some(length) {
                    last_length = Some(length);
                    let _ = shell.style().set_property("height", &format!("{length}px"));
                }
                browser.follow(&shell);
            }
            let light = light.as_ref().is_some_and(web_sys::MediaQueryList::matches);
            let display = (viewport, browser.metrics, light);
            let changed = std::mem::take(&mut browser.dirty) || last_display != Some(display);
            last_display = Some(display);
            // The browser scrolls the page. The header and the rail stay.
            let scrolls = touch && browser.smooth();
            let app = &mut browser.app;
            let colony = app.view == View::Lichen && !app.help;
            if changed {
                lichen.set_visible(colony);
                mirror.set_visible(!colony && scrolls == touch);
                page.set_visible(scrolls == touch);
                overlay.set_visible(touch && !colony);
                rail.set_visible(scrolls);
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
                let metrics = browser.metrics;
                if scrolls {
                    let header = ui::HEADER_ROWS as f64 * metrics.height;
                    buffer.resize(Rect::new(0, 0, columns, ui::HEADER_ROWS as u16));
                    buffer.reset();
                    ui::draw_header(&mut buffer, &browser.app);
                    overlay.paint(metrics, &buffer, (viewport.0, header), light);
                    let _ = screen
                        .style()
                        .set_property("height", &format!("{header}px"));

                    let (width, height) = (ui::RAIL_WIDTH + 1, browser.rail_height());
                    buffer.resize(Rect::new(0, 0, width as u16, height as u16));
                    buffer.reset();
                    ui::draw_rail(&mut buffer, &browser.app, 0..height);
                    let size = (width as f64 * metrics.width, height as f64 * metrics.height);
                    rail.paint(metrics, &buffer, size, light);
                } else {
                    buffer.resize(Rect::new(0, 0, columns, rows));
                    ui::draw(&mut buffer, &browser.app);
                    if touch {
                        overlay.paint(metrics, &buffer, viewport, light);
                    } else {
                        page.paint(metrics, &buffer, viewport, light);
                        mirror.sync(&buffer, metrics);
                    }
                }
                // The page behind the help does not scroll.
                let action = if browser.smooth() { "auto" } else { "none" };
                let _ = shell.style().set_property("touch-action", action);
            }
            if scrolls {
                // Paint the whole page once. A scroll does not paint it again.
                let app = &browser.app;
                let content = (display, app.focus, app.hovered);
                if last_page != Some(content) {
                    last_page = Some(content);
                    let height = ui::BODY_Y + app.page().rows.len();
                    buffer.resize(Rect::new(0, 0, columns, height as u16));
                    ui::draw_page(&mut buffer, app);
                    let height = height as f64 * browser.metrics.height;
                    page.paint(browser.metrics, &buffer, (viewport.0, height), light);
                    mirror.sync(&buffer, browser.metrics);
                }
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
