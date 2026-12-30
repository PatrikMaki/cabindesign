//! What the browser does for the app: its language, and files to and from the computer.

use cabin_core::Lang;
use std::cell::RefCell;
use wasm_bindgen::{JsCast, prelude::*};
use web_sys::{Blob, FileReader, HtmlAnchorElement, HtmlInputElement, Url};

thread_local! {
    /// The name and text of the file the user picked.
    static PICKED: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// Finnish for a browser in Finnish, otherwise English.
pub fn language() -> Lang {
    let language = web_sys::window().and_then(|w| w.navigator().language());
    match language {
        Some(l) if l.to_lowercase().starts_with("fi") => Lang::Fi,
        _ => Lang::En,
    }
}

/// Whether the page has caught the pointer.
pub fn has_pointer() -> bool {
    web_sys::window()
        .and_then(|w| w.document()?.pointer_lock_element())
        .is_some()
}

fn element<T: JsCast>(tag: &str) -> Option<T> {
    let document = web_sys::window()?.document()?;
    document.create_element(tag).ok()?.dyn_into().ok()
}

pub fn download(name: &str, text: &str) -> Option<()> {
    let blob = Blob::new_with_str_sequence(&js_sys::Array::of1(&text.into())).ok()?;
    let url = Url::create_object_url_with_blob(&blob).ok()?;
    let link: HtmlAnchorElement = element("a")?;
    link.set_href(&url);
    link.set_download(name);
    link.click();
    // The address stays valid until the page closes: some browsers read it only later.
    Some(())
}

/// Lets the user pick a file. [`picked_file`] gives it when it has been read.
pub fn pick_file() {
    let Some(input) = element::<HtmlInputElement>("input") else {
        return;
    };
    input.set_type("file");
    input.set_accept(".json,application/json");
    let chosen = input.clone();
    let on_change = Closure::once_into_js(move || {
        let file = chosen.files().and_then(|files| files.get(0));
        let (Some(file), Ok(reader)) = (file, FileReader::new()) else {
            return;
        };
        let (name, done) = (file.name(), reader.clone());
        let on_load = Closure::once_into_js(move || {
            let text = done.result().ok().and_then(|text| text.as_string());
            PICKED.set(Some((name, text.unwrap_or_default())));
        });
        reader.set_onloadend(Some(on_load.unchecked_ref()));
        let _ = reader.read_as_text(&file);
    });
    input.set_onchange(Some(on_change.unchecked_ref()));
    input.click();
}

pub fn picked_file() -> Option<(String, String)> {
    PICKED.take()
}
