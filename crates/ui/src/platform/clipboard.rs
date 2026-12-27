//! Copy and cut, marked sensitive so clipboard histories can skip the writing (ADR 0034).
//!
//! In the app every copy goes through `clipboard.write`: the DOM `copy` and `cut` events
//! (shortcuts, system menus) are taken over once the editor or the page had its say, and
//! menus and buttons call [`copy`]. Pasting is untouched. The demo copies as a browser does.

mod rich;

use leptos::prelude::{document, window};
use leptos::task::spawn_local;
use wa_api::WriteClipboard;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{ClipboardEvent, HtmlInputElement, HtmlTextAreaElement};

use crate::state::AppState;

const FAILED: &str = "Could not copy. Select the text and copy it by hand.";

/// A copy: the plain text, and the same with formatting.
type Taken = (String, Option<String>);

/// Takes over copy and cut for as long as the app runs.
pub fn watch(app: AppState) {
    if cfg!(feature = "demo") {
        return;
    }
    let heard = Closure::<dyn Fn(ClipboardEvent)>::new(move |event: ClipboardEvent| {
        if let Some((text, html)) = take(&event) {
            copy(app, text, html);
        }
    })
    .into_js_value();
    for name in ["copy", "cut"] {
        let _added: Result<(), JsValue> =
            window().add_event_listener_with_callback(name, heard.unchecked_ref());
    }
}

/// Puts `text` on the clipboard and says how that went.
pub fn copy_told(app: AppState, text: &str) {
    let text = text.to_owned();
    spawn_local(async move {
        let done = write(app, text, None).await;
        app.toasts.show(if done { "Copied." } else { FAILED });
    });
}

/// Puts `text` on the clipboard, with `html` as its formatted form; speaks only if it fails.
pub fn copy(app: AppState, text: String, html: Option<String>) {
    spawn_local(async move {
        if !write(app, text, html).await {
            app.toasts.show(FAILED);
        }
    });
}

/// Through the app; if the system cannot, plain text the browser's way. True once it is there.
fn write(app: AppState, text: String, html: Option<String>) -> crate::backend::LocalFuture<bool> {
    let call = WriteClipboard { text, html };
    Box::pin(async move {
        if !cfg!(feature = "demo") && app.call(&call).await.is_ok() {
            return true;
        }
        let written = window().navigator().clipboard().write_text(&call.text);
        JsFuture::from(written).await.is_ok()
    })
}

/// What a copy or cut event would put on the clipboard, taken from the browser; `None` leaves
/// the event as it is.
fn take(event: &ClipboardEvent) -> Option<Taken> {
    let taken = if event.default_prevented() {
        let data = event.clipboard_data()?;
        let read = |kind| data.get_data(kind).ok().filter(|text| !text.is_empty());
        let taken = (read("text/plain")?, read("text/html"));
        let _cleared: Result<(), JsValue> = data.clear_data();
        return Some(taken);
    } else if let Some(text) = field_selection() {
        (text, None)
    } else {
        rich::selection()?
    };
    event.prevent_default();
    if event.type_() == "cut" {
        let _cut: Result<bool, JsValue> = document()
            .unchecked_into::<web_sys::HtmlDocument>()
            .exec_command("delete");
    }
    Some(taken)
}

/// The text selected in the focused field; never of a password field, which does not copy.
fn field_selection() -> Option<String> {
    let focused = document().active_element()?;
    let (value, from, to) = if let Some(area) = focused.dyn_ref::<HtmlTextAreaElement>() {
        (area.value(), area.selection_start(), area.selection_end())
    } else {
        let input = focused.dyn_ref::<HtmlInputElement>()?;
        if input.type_() == "password" {
            return None;
        }
        (
            input.value(),
            input.selection_start(),
            input.selection_end(),
        )
    };
    let (from, to) = (from.ok()??, to.ok()??);
    slice(&value, from, to)
}

/// The part of `value` between two offsets in UTF-16 units, as the DOM counts; `None` if empty.
fn slice(value: &str, from: u32, to: u32) -> Option<String> {
    let from = usize::try_from(from).ok()?;
    let units = usize::try_from(to).ok()?.checked_sub(from)?;
    let part: Vec<u16> = value.encode_utf16().skip(from).take(units).collect();
    (!part.is_empty()).then(|| String::from_utf16_lossy(&part))
}

#[cfg(test)]
mod tests {
    use super::slice;

    #[test]
    fn a_selection_is_counted_as_the_dom_counts() {
        assert_eq!(slice("Élan 🌊 vif", 5, 7).as_deref(), Some("🌊"));
        assert_eq!(slice("Élan", 0, 4).as_deref(), Some("Élan"));
        assert_eq!(slice("Élan", 2, 2), None, "only a cursor");
        assert_eq!(slice("Élan", 3, 1), None, "backwards");
    }
}
