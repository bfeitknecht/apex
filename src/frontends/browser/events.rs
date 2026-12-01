//! Event listeners that live as long as the page.

use wasm_bindgen::closure::Closure;
use wasm_bindgen::convert::FromWasmAbi;
use wasm_bindgen::JsCast;
use web_sys::{AddEventListenerOptions, EventTarget};

/// Call `handler` for every `name` event. Returns `false` if that failed.
pub fn listen<E>(target: &EventTarget, name: &str, handler: impl FnMut(E) + 'static) -> bool
where
    E: FromWasmAbi + 'static,
{
    add(target, name, &AddEventListenerOptions::new(), handler)
}

/// Like [`listen`], for a handler that calls `prevent_default` on an event
/// that browsers treat as passive.
pub fn listen_active<E>(target: &EventTarget, name: &str, handler: impl FnMut(E) + 'static) -> bool
where
    E: FromWasmAbi + 'static,
{
    let options = AddEventListenerOptions::new();
    options.set_passive(false);
    add(target, name, &options, handler)
}

fn add<E>(
    target: &EventTarget,
    name: &str,
    options: &AddEventListenerOptions,
    handler: impl FnMut(E) + 'static,
) -> bool
where
    E: FromWasmAbi + 'static,
{
    let closure = Closure::<dyn FnMut(E)>::new(handler);
    let added = target
        .add_event_listener_with_callback_and_add_event_listener_options(
            name,
            closure.as_ref().unchecked_ref(),
            options,
        )
        .is_ok();
    closure.forget();
    added
}
