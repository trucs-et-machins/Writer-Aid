//! The Tauri host: `invoke("call", { request })`, app events and the Android back button.
//! It never opens web pages or dialogs itself: Rust does, through calls.
//!
//! `withGlobalTauri` is off, so there is no `@tauri-apps/api` global: this module talks to
//! `window.__TAURI_INTERNALS__` (`invoke`, `transformCallback`), which Tauri's own init script
//! always injects and which the official API wraps the same way.

use js_sys::{JSON, Reflect};
use serde::Serialize;
use serde_json::{Value, json};
use wa_api::{ApiError, PickFolder, Request};
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::prelude::wasm_bindgen;
use wasm_bindgen_futures::spawn_local;

use super::LocalFuture;

/// What a call reports when the app answered with something that is not an `ApiError`.
const NO_ANSWER: &str = "the app did not answer this call";
/// What a reply that is not JSON reports.
const NOT_JSON: &str = "the reply was not JSON";

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = ["window", "__TAURI_INTERNALS__"], js_name = invoke, catch)]
    async fn ipc_invoke(command: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI_INTERNALS__"], js_name = transformCallback, catch)]
    fn ipc_callback(handler: &JsValue, once: bool) -> Result<u32, JsValue>;
}

/// The arguments of the app's single `call` command.
#[derive(Serialize)]
struct Args<'a> {
    request: &'a Request,
}

/// Sends one request to the app's `call` command.
pub fn send(request: &Request) -> LocalFuture<Result<Value, ApiError>> {
    let args = to_js(&Args { request });
    Box::pin(async move {
        let args = args.ok_or_else(|| ApiError::Invalid(NOT_JSON.to_owned()))?;
        match ipc_invoke("call", args).await {
            Ok(reply) => from_js(&reply).ok_or_else(|| ApiError::Invalid(NOT_JSON.to_owned())),
            Err(error) => Err(from_js(&error)
                .and_then(|value| serde_json::from_value(value).ok())
                .unwrap_or_else(|| ApiError::Unsupported(NO_ANSWER.to_owned()))),
        }
    })
}

/// Calls `handler` with the payload of every app event named `event`.
pub fn listen(event: &'static str, mut handler: impl FnMut(Value) + 'static) {
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        if let Some(value) = field(&message, "payload").as_ref().and_then(from_js) {
            handler(value);
        }
    })
    .into_js_value();
    let Ok(id) = ipc_callback(&closure, false) else {
        return;
    };
    let args = to_js(&json!({ "event": event, "target": { "kind": "Any" }, "handler": id }));
    spawn_local(async move {
        if let Some(args) = args {
            let _listening: Result<JsValue, JsValue> =
                ipc_invoke("plugin:event|listen", args).await;
        }
    });
}

/// Android: calls `handler(can_go_back)` instead of the default back action.
pub fn on_back_button(mut handler: impl FnMut(bool) + 'static) {
    if !crate::platform::is_android() {
        return;
    }
    let closure = Closure::<dyn FnMut(JsValue)>::new(move |message: JsValue| {
        if let Some(payload) = field(&message, "message") {
            let back = field(&payload, "canGoBack").and_then(|back| back.as_bool());
            handler(back.unwrap_or(false));
        }
    })
    .into_js_value();
    let Ok(id) = ipc_callback(&closure, false) else {
        return;
    };
    let args = to_js(&json!({ "event": "back-button", "handler": format!("__CHANNEL__:{id}") }));
    spawn_local(async move {
        let Some(args) = args else { return };
        if ipc_invoke("plugin:app|register_listener", args.clone())
            .await
            .is_err()
        {
            let _older: Result<JsValue, JsValue> =
                ipc_invoke("plugin:app|registerListener", args).await;
        }
    });
}

/// Leaves the app (Android back on the last screen).
pub fn exit() {
    spawn_local(async {
        if let Some(args) = to_js(&json!({ "code": 0 })) {
            let _exited: Result<JsValue, JsValue> = ipc_invoke("plugin:app|exit", args).await;
        }
    });
}

/// Whether the app can show a native folder picker (desktop only).
pub fn has_folder_picker() -> bool {
    !crate::platform::is_android()
}

/// Whether folders are those of a phone, chosen in the app with "All files access".
pub fn phone_folders() -> bool {
    cfg!(target_arch = "wasm32") && crate::platform::is_android()
}

/// Asks the app for a folder with its native picker; `None` if cancelled or unavailable.
pub fn pick_folder(title: &str) -> LocalFuture<Option<String>> {
    let asked = super::call(&PickFolder {
        title: title.to_owned(),
    });
    Box::pin(async move { asked.await.ok().flatten() })
}

/// Said before the words of a written export: nothing to add, the files are on disk.
pub const EXPORT_NOTE: &str = "";

/// Screenshot states exist only in the demo: always `None`.
pub const fn preview() -> Option<String> {
    None
}

/// Screenshot states exist only in the demo: always `None`.
pub const fn preview_place() -> Option<String> {
    None
}

/// Screenshot states exist only in the demo: always `None`.
pub const fn preview_app_key() -> Option<&'static str> {
    None
}

/// `value.name`, unless it is missing (`undefined` or `null`).
fn field(value: &JsValue, name: &str) -> Option<JsValue> {
    let found = Reflect::get(value, &JsValue::from_str(name)).ok()?;
    (!found.is_undefined() && !found.is_null()).then_some(found)
}

/// Serializable data as a JS value, through a JSON string.
fn to_js<T: Serialize>(value: &T) -> Option<JsValue> {
    let text = serde_json::to_string(value).ok()?;
    JSON::parse(&text).ok()
}

/// A JS value as JSON, through a JSON string; `undefined` becomes `null`.
fn from_js(value: &JsValue) -> Option<Value> {
    if value.is_undefined() {
        return Some(Value::Null);
    }
    let text: String = JSON::stringify(value).ok()?.into();
    serde_json::from_str(&text).ok()
}
