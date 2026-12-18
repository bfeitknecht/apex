//! Keyboard, mouse, wheel and touch, decoded into calls on the shared state.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use wasm_bindgen::JsCast;
use web_sys::{Document, Element, Event, KeyboardEvent, MouseEvent, TouchEvent, WheelEvent};

use super::{listen, open, Shared};
use crate::app::Command;

/// Character keys of the application. The browser keeps all other keys.
const APPLICATION_KEYS: &str = "123456789hjkl nNgGr-+=0?";

/// Pointer travel in pixels above which a press is a text selection.
const DRAG_THRESHOLD: f64 = 4.0;

/// Wheel travel in pixels that makes one row, and the most rows per event.
const WHEEL_STEP: f64 = 24.0;
const WHEEL_MAX_ROWS: i32 = 8;

/// Finger travel in pixels below which a touch is a tap.
const TAP_SLOP: f64 = 10.0;

/// Glide speed in pixels per millisecond below which the page settles.
const GLIDE_MIN: f64 = 0.05;

/// Velocity kept per 16 ms of glide.
const GLIDE_DECAY: f64 = 0.95;

/// A finger that rests this long before it lifts does not glide.
const REST_MS: f64 = 80.0;

/// The text size factor of one Cmd+ / Cmd- step, and the largest of one wheel event.
const ZOOM_STEP: f64 = 1.1;

/// Wheel pixels of a trackpad pinch (Ctrl+wheel) that change the text size by
/// the factor e.
const ZOOM_WHEEL: f64 = 100.0;

/// The text size at the start of the current pinch. `None` when no pinch runs.
type Pinch = Rc<Cell<Option<f64>>>;

pub(super) fn install(document: &Document, state: &Shared) {
    let window = web_sys::window().expect("a browser has a window");
    let pinch = Rc::new(Cell::new(None::<f64>));
    keyboard(&window, state);
    mouse(&window, document, state);
    wheel(&window, state, &pinch);
    gesture(&window, state, &pinch);
    touch(&window, state, &pinch);
}

/// Run `action` on the state and open the URL it returns, after the borrow.
fn with(state: &Shared, action: impl FnOnce(&mut super::Browser) -> Option<&'static str>) {
    let url = match state.try_borrow_mut() {
        Ok(mut browser) => action(&mut browser),
        Err(_) => return log!("busy: input dropped"),
    };
    if let Some(url) = url {
        open(url);
    }
}

fn keyboard(window: &web_sys::Window, state: &Shared) {
    let state = state.clone();
    listen(window, "keydown", false, move |event: KeyboardEvent| {
        if is_typing(&event) || event.alt_key() {
            return;
        }
        // Cmd or Ctrl with + - 0 sets the text size instead of the browser zoom.
        if event.ctrl_key() || event.meta_key() {
            let factor = match event.key().as_str() {
                "+" | "=" => ZOOM_STEP,
                "-" | "_" => 1.0 / ZOOM_STEP,
                "0" => 0.0,
                _ => return,
            };
            event.prevent_default();
            with(&state, |browser| {
                browser.set_zoom(if factor == 0.0 {
                    1.0
                } else {
                    browser.zoom * factor
                });
                None
            });
            return;
        }
        let Some(command) = decode(&event.key(), event.shift_key()) else {
            return;
        };
        event.prevent_default();
        with(&state, |browser| browser.command(command));
    });
}

/// Whether the key goes into a form field.
fn is_typing(event: &KeyboardEvent) -> bool {
    let target = event.target().and_then(|t| t.dyn_into::<Element>().ok());
    target.is_some_and(|target| {
        matches!(target.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT")
            || target.has_attribute("contenteditable")
    })
}

fn decode(key: &str, shift: bool) -> Option<Command> {
    Some(match key {
        "Escape" => Command::Back,
        "Enter" => Command::Activate,
        "Tab" if shift => Command::FocusPrevious,
        "Tab" => Command::FocusNext,
        "ArrowLeft" => Command::SectionPrevious,
        "ArrowRight" => Command::SectionNext,
        "ArrowUp" => Command::LineUp,
        "ArrowDown" => Command::LineDown,
        "PageUp" => Command::PageUp,
        "PageDown" => Command::PageDown,
        "Home" => Command::Top,
        "End" => Command::Bottom,
        _ => {
            let mut characters = key.chars();
            let character = characters.next()?;
            if characters.next().is_some() || !APPLICATION_KEYS.contains(character) {
                return None;
            }
            Command::Key(character)
        }
    })
}

/// Hover, click and text selection. The text layer covers the page, so the
/// listeners sit on the window and also see clicks on the colony.
fn mouse(window: &web_sys::Window, document: &Document, state: &Shared) {
    let layer = document.get_element_by_id("selectable-text");
    let hover_state = state.clone();
    listen(window, "mousemove", true, move |event: MouseEvent| {
        let Ok(mut browser) = hover_state.try_borrow_mut() else {
            return;
        };
        let (x, y) = browser.cell_at(event.client_x() as f64, event.client_y() as f64);
        let clickable = browser.app.hover(x, y);
        if let Some(layer) = &layer {
            let _ = layer.set_attribute("data-clickable", if clickable { "true" } else { "false" });
        }
    });

    // The pointer left the window.
    let leave_state = state.clone();
    listen(window, "mouseout", true, move |event: MouseEvent| {
        if event.related_target().is_none() {
            if let Ok(mut browser) = leave_state.try_borrow_mut() {
                browser.app.clear_hover();
            }
        }
    });

    let pressed = Rc::new(RefCell::new(None::<(f64, f64)>));
    let press = pressed.clone();
    listen(window, "mousedown", true, move |event: MouseEvent| {
        *press.borrow_mut() = Some((event.client_x() as f64, event.client_y() as f64));
    });

    let click_state = state.clone();
    listen(window, "click", true, move |event: MouseEvent| {
        let (x, y) = (event.client_x() as f64, event.client_y() as f64);
        let dragged = pressed.borrow_mut().take().is_some_and(|(from_x, from_y)| {
            (from_x - x).abs() > DRAG_THRESHOLD || (from_y - y).abs() > DRAG_THRESHOLD
        });
        // A drag selects text and keeps its selection.
        if !dragged {
            clear_selection();
            with(&click_state, |browser| browser.click(x, y));
        }
    });
}

fn clear_selection() {
    if let Some(Ok(Some(selection))) = web_sys::window().map(|window| window.get_selection()) {
        if !selection.is_collapsed() {
            let _ = selection.remove_all_ranges();
        }
    }
}

/// The wheel and the trackpad scroll by whole rows. Ctrl+wheel (a trackpad
/// pinch in Chrome and Firefox) sets the text size.
fn wheel(window: &web_sys::Window, state: &Shared, pinch: &Pinch) {
    let (state, pinch) = (state.clone(), pinch.clone());
    let mut travel = 0.0_f64;
    listen(window, "wheel", false, move |event: WheelEvent| {
        event.prevent_default();
        let unit = match event.delta_mode() {
            WheelEvent::DOM_DELTA_LINE => 16.0,
            WheelEvent::DOM_DELTA_PAGE => super::viewport().1,
            _ => 1.0,
        };
        let delta = event.delta_y() * unit;
        if event.ctrl_key() {
            // A Safari pinch sends gesture events too: they set the size.
            if pinch.get().is_none() {
                let step = ZOOM_STEP.ln();
                let factor = (-delta / ZOOM_WHEEL).clamp(-step, step).exp();
                with(&state, |browser| {
                    browser.set_zoom(browser.zoom * factor);
                    None
                });
            }
            return;
        }
        if travel.signum() != delta.signum() {
            travel = 0.0;
        }
        travel += delta;
        if travel.abs() < WHEEL_STEP {
            return;
        }
        let rows = ((travel / WHEEL_STEP) as i32).clamp(-WHEEL_MAX_ROWS, WHEEL_MAX_ROWS);
        travel = (travel - rows as f64 * WHEEL_STEP).clamp(-WHEEL_STEP, WHEEL_STEP);
        with(&state, |browser| {
            browser.navigate(rows);
            None
        });
    });
}

/// Safari sends a pinch as gesture events. Without `prevent_default` Safari
/// zooms the page and blurs the canvas. On a touch screen the touch
/// listeners set the size, and these only stop the page zoom.
fn gesture(window: &web_sys::Window, state: &Shared, pinch: &Pinch) {
    let own = Rc::new(Cell::new(false));
    let (start_pinch, start_own, start_state) = (pinch.clone(), own.clone(), state.clone());
    listen(window, "gesturestart", false, move |event: Event| {
        event.prevent_default();
        if start_pinch.get().is_none() {
            if let Ok(browser) = start_state.try_borrow() {
                start_pinch.set(Some(browser.zoom));
                start_own.set(true);
            }
        }
    });

    let (change_pinch, change_own, state) = (pinch.clone(), own.clone(), state.clone());
    listen(window, "gesturechange", false, move |event: Event| {
        event.prevent_default();
        let scale = js_sys::Reflect::get(&event, &"scale".into())
            .ok()
            .and_then(|scale| scale.as_f64());
        if let (true, Some(zoom), Some(scale)) = (change_own.get(), change_pinch.get(), scale) {
            with(&state, |browser| {
                browser.set_zoom(zoom * scale);
                None
            });
        }
    });

    let pinch = pinch.clone();
    listen(window, "gestureend", false, move |event: Event| {
        event.prevent_default();
        if own.replace(false) {
            pinch.set(None);
        }
    });
}

/// The distance between the first two touches of `event`.
fn spread(event: &TouchEvent) -> Option<f64> {
    let touches = event.touches();
    let (a, b) = (touches.item(0)?, touches.item(1)?);
    let (dx, dy) = (
        f64::from(a.client_x() - b.client_x()),
        f64::from(a.client_y() - b.client_y()),
    );
    Some(dx.hypot(dy)).filter(|spread| *spread > 0.0)
}

#[derive(Default)]
struct Touch {
    start: Option<(f64, f64)>,
    last_y: f64,
    last_ms: f64,
    /// Pixels per millisecond. Positive moves the content up.
    velocity: f64,
    moved: bool,
    /// The distance of two fingers at the start of a pinch.
    spread: Option<f64>,
}

/// The page follows the finger by pixels and glides on after release (see
/// [`glide`]). A tap clicks. Two fingers set the text size.
fn touch(window: &web_sys::Window, state: &Shared, pinch: &Pinch) {
    let touch = Rc::new(RefCell::new(Touch::default()));

    let (start, start_state, start_pinch) = (touch.clone(), state.clone(), pinch.clone());
    listen(window, "touchstart", true, move |event: TouchEvent| {
        if let Some(spread) = spread(&event) {
            // A pinch is no tap and no scroll.
            if let Ok(mut browser) = start_state.try_borrow_mut() {
                browser.glide = None;
                start_pinch.set(Some(browser.zoom));
                *start.borrow_mut() = Touch {
                    spread: Some(spread),
                    ..Touch::default()
                };
            }
            return;
        }
        if let Some(point) = event.touches().item(0) {
            let (x, y) = (point.client_x() as f64, point.client_y() as f64);
            *start.borrow_mut() = Touch {
                start: Some((x, y)),
                last_y: y,
                last_ms: js_sys::Date::now(),
                ..Touch::default()
            };
            // A new touch stops the glide.
            if let Ok(mut browser) = start_state.try_borrow_mut() {
                browser.glide = None;
            }
        }
    });

    let (follow, follow_state, follow_pinch) = (touch.clone(), state.clone(), pinch.clone());
    listen(window, "touchmove", false, move |event: TouchEvent| {
        let Some(point) = event.touches().item(0) else {
            return;
        };
        let mut touch = follow.borrow_mut();
        if let Some(from) = touch.spread {
            event.prevent_default();
            if let (Some(zoom), Some(to)) = (follow_pinch.get(), spread(&event)) {
                with(&follow_state, |browser| {
                    browser.set_zoom(zoom * to / from);
                    None
                });
            }
            return;
        }
        let Some((start_x, start_y)) = touch.start else {
            return;
        };
        let (x, y) = (point.client_x() as f64, point.client_y() as f64);
        if !touch.moved {
            let (dx, dy) = (x - start_x, y - start_y);
            if dy.abs() < TAP_SLOP || dx.abs() > dy.abs() {
                return;
            }
            touch.moved = true;
            touch.last_y = y;
        }
        event.prevent_default();
        let now = js_sys::Date::now();
        let pixels = touch.last_y - y;
        // Smoothed, so that one jittery event does not decide the glide.
        touch.velocity = 0.8 * (pixels / (now - touch.last_ms).max(1.0)) + 0.2 * touch.velocity;
        touch.last_y = y;
        touch.last_ms = now;
        if let Ok(mut browser) = follow_state.try_borrow_mut() {
            browser.scroll_pixels(pixels);
        }
    });

    let state = state.clone();
    let pinch = pinch.clone();
    listen(window, "touchend", false, move |event: TouchEvent| {
        if touch.borrow().spread.is_some() {
            // The pinch ends with its first finger. The other finger does nothing.
            if event.touches().length() < 2 {
                pinch.set(None);
                touch.borrow_mut().spread = None;
            }
            return;
        }
        let (start, moved) = {
            let mut touch = touch.borrow_mut();
            (touch.start.take(), touch.moved)
        };
        let (Some((x, y)), Some(point)) = (start, event.changed_touches().item(0)) else {
            return;
        };
        if moved {
            event.prevent_default();
            let (velocity, last_ms) = {
                let touch = touch.borrow();
                (touch.velocity, touch.last_ms)
            };
            let resting = js_sys::Date::now() - last_ms > REST_MS;
            let velocity = if resting { 0.0 } else { velocity };
            log!("glide at {velocity:.2} px/ms");
            if let Ok(mut browser) = state.try_borrow_mut() {
                browser.glide = Some(velocity);
            }
            return;
        }
        let (dx, dy) = (point.client_x() as f64 - x, point.client_y() as f64 - y);
        if dx.abs() < TAP_SLOP && dy.abs() < TAP_SLOP {
            // No synthetic click follows: it would click a second time.
            event.prevent_default();
            with(&state, |browser| browser.click(x, y));
        }
    });
}

/// One frame of the glide after a touch: scroll on until the glide is slow,
/// then settle on a whole row. The frame loop calls it.
pub(super) fn glide(browser: &mut super::Browser, elapsed: f64) {
    let Some(mut velocity) = browser.glide else {
        return;
    };
    let elapsed = elapsed.clamp(1.0, 64.0);
    if velocity.abs() >= GLIDE_MIN {
        // At an end of the page the glide stops and the page settles.
        if !browser.scroll_pixels(velocity * elapsed) {
            velocity = 0.0;
        }
        browser.glide = Some(velocity * GLIDE_DECAY.powf(elapsed / 16.0));
    } else if !browser.settle() {
        browser.glide = None;
    }
}
