//! The mouse wheel and the trackpad.

use web_sys::{WheelEvent, Window};

use super::events::listen_active;
use super::Shared;

/// Wheel travel in pixels that makes one scroll step.
const STEP: f64 = 24.0;

/// Scroll steps per event.
const MAX_STEPS: i32 = 8;

/// Pixels per line, for browsers that report lines.
const LINE_PIXELS: f64 = 16.0;

pub(super) fn install(window: &Window, state: &Shared) {
    let state = state.clone();
    let mut accumulated = 0.0_f64;
    listen_active(window, "wheel", move |event: WheelEvent| {
        event.prevent_default();
        let delta = event.delta_y() * unit(&event);
        if accumulated.signum() != delta.signum() {
            accumulated = 0.0;
        }
        accumulated += delta;
        if accumulated.abs() < STEP {
            return;
        }
        let steps = ((accumulated.abs() / STEP) as i32).clamp(1, MAX_STEPS);
        let direction = if accumulated > 0.0 { 1 } else { -1 };
        if let Ok(mut app) = state.try_borrow_mut() {
            app.navigate(direction * steps);
        }
        accumulated -= direction as f64 * steps as f64 * STEP;
        accumulated = accumulated.clamp(-STEP, STEP);
    });
}

/// Pixels per unit of the event's delta.
fn unit(event: &WheelEvent) -> f64 {
    match event.delta_mode() {
        WheelEvent::DOM_DELTA_LINE => LINE_PIXELS,
        WheelEvent::DOM_DELTA_PAGE => web_sys::window()
            .and_then(|window| window.inner_height().ok())
            .and_then(|value| value.as_f64())
            .unwrap_or(600.0),
        _ => 1.0,
    }
}
