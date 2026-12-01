//! Touch: the page follows the finger and glides on after release. A tap
//! activates the link under it.

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{TouchEvent, Window};

use super::events::{listen, listen_active};
use super::surfaces::Viewport;
use super::{pointer, Shared};

/// Finger travel in pixels below which a touch is a tap.
const TAP_SLOP: i32 = 10;

/// Glide speed in pixels per millisecond below which momentum stops.
const GLIDE_MIN: f64 = 0.05;

/// Velocity kept per [`FRAME_MS`] of glide.
const GLIDE_DECAY: f64 = 0.95;
const FRAME_MS: f64 = 16.0;

/// A finger that rests this long before it lifts does not glide.
const REST_MS: f64 = 80.0;

/// The callback of a glide. It schedules itself again.
type FrameSlot = Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>>;

#[derive(Default)]
struct Touch {
    start: Option<(i32, i32)>,
    last_y: f64,
    last_ms: f64,
    /// Pixels not yet turned into whole rows.
    carry: f64,
    /// Pixels per millisecond. Positive moves the content up.
    velocity: f64,
    moved: bool,
    /// Generation of the running glide. A new touch stops it.
    glide: u32,
}

impl Touch {
    fn begin(&mut self, x: i32, y: i32) {
        *self = Self {
            start: Some((x, y)),
            last_y: y as f64,
            last_ms: js_sys::Date::now(),
            glide: self.glide.wrapping_add(1),
            ..Self::default()
        };
    }

    /// Follow the finger. Returns the pixels to scroll once this is a drag.
    fn follow(&mut self, x: i32, y: i32) -> Option<f64> {
        let (start_x, start_y) = self.start?;
        if !self.moved {
            let (dx, dy) = (x - start_x, y - start_y);
            if dy.abs() < TAP_SLOP || dx.abs() > dy.abs() {
                return None;
            }
            self.moved = true;
            self.last_y = y as f64;
        }
        let now = js_sys::Date::now();
        let pixels = self.last_y - y as f64;
        let elapsed = (now - self.last_ms).max(1.0);
        // Smoothed, so that one jittery event does not decide the glide.
        self.velocity = 0.8 * (pixels / elapsed) + 0.2 * self.velocity;
        self.last_y = y as f64;
        self.last_ms = now;
        Some(pixels)
    }

    /// Scroll by whole rows. Returns `false` at an end of the page.
    fn scroll(&mut self, state: &Shared, pixels: f64) -> bool {
        let Ok(mut app) = state.try_borrow_mut() else {
            return true;
        };
        let (_, row) = Viewport::current().cell_for(app.width as u16, app.height as u16);
        self.carry += pixels;
        let rows = (self.carry / row).trunc() as i32;
        if rows == 0 {
            return true;
        }
        self.carry -= rows as f64 * row;
        let before = app.scroll_offset;
        app.clear_hover();
        app.navigate(rows);
        app.scroll_offset != before
    }
}

pub(super) fn install(window: &Window, state: &Shared) {
    let touch = Rc::new(RefCell::new(Touch::default()));

    let start_touch = touch.clone();
    listen(window, "touchstart", move |event: TouchEvent| {
        if let Some(point) = event.touches().item(0) {
            start_touch
                .borrow_mut()
                .begin(point.client_x(), point.client_y());
        }
    });

    let (move_touch, move_state) = (touch.clone(), state.clone());
    listen_active(window, "touchmove", move |event: TouchEvent| {
        let Some(point) = event.touches().item(0) else {
            return;
        };
        let mut touch = move_touch.borrow_mut();
        if let Some(pixels) = touch.follow(point.client_x(), point.client_y()) {
            event.prevent_default();
            touch.scroll(&move_state, pixels);
        }
    });

    let state = state.clone();
    listen_active(window, "touchend", move |event: TouchEvent| {
        let start = touch.borrow_mut().start.take();
        let (Some((x, y)), Some(point)) = (start, event.changed_touches().item(0)) else {
            return;
        };
        if touch.borrow().moved {
            event.prevent_default();
            release(&state, &touch);
            return;
        }
        let (dx, dy) = (point.client_x() - x, point.client_y() - y);
        if dx.abs() < TAP_SLOP && dy.abs() < TAP_SLOP {
            pointer::press(&state, x, y);
            event.prevent_default();
        }
    });
}

/// The finger lifted after a drag.
fn release(state: &Shared, touch: &Rc<RefCell<Touch>>) {
    let (velocity, glide, last_ms) = {
        let touch = touch.borrow();
        (touch.velocity, touch.glide, touch.last_ms)
    };
    if js_sys::Date::now() - last_ms <= REST_MS && velocity.abs() >= GLIDE_MIN {
        glide_on(state.clone(), touch.clone(), glide, velocity);
    }
}

/// Scroll on, frame by frame, until the glide is slow, reaches an end or a new
/// touch starts.
fn glide_on(state: Shared, touch: Rc<RefCell<Touch>>, glide: u32, mut velocity: f64) {
    let frame: FrameSlot = Rc::new(RefCell::new(None));
    let next = frame.clone();
    let mut last: Option<f64> = None;
    *frame.borrow_mut() = Some(Closure::new(move |now: f64| {
        let elapsed = last.map_or(FRAME_MS, |last| (now - last).clamp(1.0, 64.0));
        last = Some(now);
        let running = {
            let mut touch = touch.borrow_mut();
            touch.glide == glide
                && velocity.abs() >= GLIDE_MIN
                && touch.scroll(&state, velocity * elapsed)
        };
        velocity *= GLIDE_DECAY.powf(elapsed / FRAME_MS);
        if running {
            request_frame(next.borrow().as_ref());
        } else {
            // Dropping the closure breaks the Rc cycle.
            next.borrow_mut().take();
        }
    }));
    request_frame(frame.borrow().as_ref());
}

fn request_frame(callback: Option<&Closure<dyn FnMut(f64)>>) {
    if let (Some(window), Some(callback)) = (web_sys::window(), callback) {
        let _ = window.request_animation_frame(callback.as_ref().unchecked_ref());
    }
}
