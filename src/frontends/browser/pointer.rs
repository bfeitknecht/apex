//! The mouse: hover, click and text selection.

use std::cell::Cell;
use std::io;
use std::rc::Rc;

use ratzilla::event::MouseEventKind;
use ratzilla::ratatui::{backend::Backend, Terminal};
use ratzilla::{CellSized, WebEventHandler, WebRenderer};
use wasm_bindgen::JsCast;
use web_sys::{Document, HtmlElement, MouseEvent};

use super::events::listen;
use super::surfaces::Viewport;
use super::{open, Shared};
use crate::App;

/// Pointer travel in pixels above which a press is a text selection.
const DRAG_THRESHOLD: i32 = 4;

pub(super) fn install<B>(terminal: &mut Terminal<B>, document: &Document, state: &Shared)
where
    B: Backend<Error = io::Error> + WebEventHandler + CellSized + 'static,
{
    install_text_layer(document, state);
    install_grid(terminal, state.clone());
}

/// The grid cell under a CSS pixel.
fn cell(app: &App, x: i32, y: i32) -> (usize, usize) {
    Viewport::current().cell_at(x, y, app.width as u16, app.height as u16)
}

/// Click the CSS pixel `(x, y)` and open the link under it.
pub(super) fn press(state: &Shared, x: i32, y: i32) {
    let url = {
        let mut app = state.borrow_mut();
        let (column, row) = cell(&app, x, y);
        app.click(column, row)
    };
    if let Some(url) = url {
        open(url);
    }
}

fn install_text_layer(document: &Document, state: &Shared) {
    let Some(layer) = document
        .get_element_by_id("selectable-text")
        .and_then(|element| element.dyn_into::<HtmlElement>().ok())
    else {
        return;
    };

    let (hover_state, hover_layer) = (state.clone(), layer.clone());
    listen(&layer, "mousemove", move |event: MouseEvent| {
        let Ok(mut app) = hover_state.try_borrow_mut() else {
            return;
        };
        let (x, y) = cell(&app, event.client_x(), event.client_y());
        let clickable = if app.hover(x, y) { "true" } else { "false" };
        let _ = hover_layer.set_attribute("data-clickable", clickable);
    });

    let leave_state = state.clone();
    listen(&layer, "mouseleave", move |_: MouseEvent| {
        if let Ok(mut app) = leave_state.try_borrow_mut() {
            app.clear_hover();
        }
    });

    let pressed = Rc::new(Cell::new(None::<(i32, i32)>));
    let press_slot = pressed.clone();
    listen(&layer, "mousedown", move |event: MouseEvent| {
        press_slot.set(Some((event.client_x(), event.client_y())));
    });

    let click_state = state.clone();
    listen(&layer, "click", move |event: MouseEvent| {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let (x, y) = (event.client_x(), event.client_y());
        let dragged = pressed.take().is_some_and(|(from_x, from_y)| {
            (from_x - x).abs() > DRAG_THRESHOLD || (from_y - y).abs() > DRAG_THRESHOLD
        });
        // A drag selects text and keeps its selection.
        if !dragged {
            clear_selection();
            press(&click_state, x, y);
        }
        focus_canvas(&document);
    });
}

fn clear_selection() {
    if let Some(Ok(Some(selection))) = web_sys::window().map(|window| window.get_selection()) {
        if !selection.is_collapsed() {
            let _ = selection.remove_all_ranges();
        }
    }
}

/// Clicks outside the text layer.
fn install_grid<B>(terminal: &mut Terminal<B>, state: Shared)
where
    B: Backend<Error = io::Error> + WebEventHandler + CellSized + 'static,
{
    let _ = terminal.on_mouse_event(move |event| {
        if matches!(event.kind, MouseEventKind::SingleClick(_)) {
            let url = state
                .borrow_mut()
                .click(event.col as usize, event.row as usize);
            if let Some(url) = url {
                open(url);
            }
        }
    });
}

/// Give the rendered canvas the focus, so that it receives input.
pub(super) fn focus_canvas(document: &Document) {
    if let Ok(Some(element)) =
        document.query_selector("canvas:not(#lichen-pixels):not(#unicode-glyph), #grid")
    {
        if let Some(element) = element.dyn_ref::<HtmlElement>() {
            let _ = element.set_attribute("tabindex", "0");
            let _ = element.focus();
        }
    }
}
