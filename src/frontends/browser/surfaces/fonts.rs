//! Fonts of the Unicode specimens, loaded on demand.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use crate::app::{App, FontStatus};

/// Font loading state per family, shared with the request futures.
#[derive(Clone, Default)]
pub struct FontCache {
    states: Rc<RefCell<BTreeMap<&'static str, FontStatus>>>,
}

impl FontCache {
    /// Ask for the specimen's font once, then report the cached state.
    pub fn status(&self, app: &App) -> FontStatus {
        let Some(unicode) = app.unicode.as_ref() else {
            return FontStatus::NotRequested;
        };
        let family = unicode.font_family();
        let glyph = unicode.glyph().to_string();
        let state = self
            .states
            .borrow()
            .get(family)
            .copied()
            .unwrap_or_default();
        if state == FontStatus::NotRequested {
            self.load(family, glyph);
            FontStatus::Loading
        } else {
            state
        }
    }

    fn load(&self, family: &'static str, glyph: String) {
        self.states.borrow_mut().insert(family, FontStatus::Loading);
        let states = self.clone();
        wasm_bindgen_futures::spawn_local(async move {
            let Some(document) = web_sys::window().and_then(|window| window.document()) else {
                states
                    .states
                    .borrow_mut()
                    .insert(family, FontStatus::Failed);
                return;
            };
            let loaded = wasm_bindgen_futures::JsFuture::from(
                document
                    .fonts()
                    .load_with_text(&format!("100px '{family}'"), &glyph),
            )
            .await;
            let ready = loaded
                .map(|faces| js_sys::Array::from(&faces).length() > 0)
                .unwrap_or(false);
            states.states.borrow_mut().insert(
                family,
                if ready {
                    FontStatus::Ready
                } else {
                    FontStatus::Failed
                },
            );
        });
    }
}
