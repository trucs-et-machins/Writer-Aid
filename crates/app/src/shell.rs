//! Tauri glue: plugins, the `call` command, native folder pickers, events, app lifecycle.
//!
//! The opener and dialog plugins are used from Rust only; the UI gets no permission for them.

mod biometric;
mod clipboard;
mod folders;
mod keyboard;
mod keystore;
pub(crate) mod pick_image;
mod share;
mod storage;
mod suspend;
mod web;

use std::sync::Arc;

use serde_json::Value;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Emitter as _, Manager as _, RunEvent, Wry};
use wa_api::{
    ApiError, AskStorageAccess, Call as _, DropboxBegin, ForgetVault, GetKeyboard, NextcloudBegin,
    PickFolder, PickImage, RecoverVault, Request, TakeShared, WriteClipboard,
};

use crate::fence::Fence;
use crate::paths::Paths;
use crate::session::{Event, Notify, SessionManager};
use crate::timers;

/// What the shell hands to Tauri to manage.
struct Shell {
    manager: Arc<SessionManager>,
}

/// Builds the app and runs it until it exits.
pub(crate) fn run() {
    let builder = tauri::Builder::default()
        .plugin(log_plugin())
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![call]);
    let builder = pick_image::install(builder);
    let builder = clipboard::install(keystore::install(watch_background(builder)));
    let builder = share::install(keyboard::install(builder));
    match storage::install(builder).build(context()) {
        Ok(app) => app.run(|handle, event| {
            if matches!(event, RunEvent::Exit)
                && let Some(shell) = handle.try_state::<Shell>()
            {
                shell.manager.shutdown();
            }
        }),
        Err(err) => log::error!("the app could not start: {err}"),
    }
}

/// The context generated from `tauri.conf.json` and the capabilities.
#[expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    clippy::large_stack_frames,
    reason = "tauri::generate_context! expands to std::process::exit, a HashMap and a big closure"
)]
fn context() -> tauri::Context<Wry> {
    tauri::generate_context!()
}

/// Logs to stdout on desktop and to logcat on Android. Messages never carry writing.
fn log_plugin() -> TauriPlugin<Wry> {
    tauri_plugin_log::Builder::new()
        .clear_targets()
        .target(tauri_plugin_log::Target::new(
            tauri_plugin_log::TargetKind::Stdout,
        ))
        .level(log::LevelFilter::Info)
        .level_for("ureq", log::LevelFilter::Warn)
        .level_for("rustls", log::LevelFilter::Warn)
        .build()
}

/// Turns off core dumps, then opens the session manager on this build's data folder and
/// starts its threads.
///
/// Windows: the local folder (`%LOCALAPPDATA%`), never the roaming one, which a roaming
/// profile copies to a server and to every PC the writer signs in to. Elsewhere both are
/// the same folder.
fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    crate::hardening::no_core_dumps();
    let fence = Fence::current();
    let app_data = if cfg!(windows) {
        app.path().app_local_data_dir()?
    } else {
        app.path().app_data_dir()?
    };
    let root = fence.data_root(&app_data);
    let handle = app.handle().clone();
    let notify: Notify = Box::new(move |event| emit(&handle, &event));
    let manager = Arc::new(SessionManager::start(
        Paths::within(app_data, root),
        fence,
        notify,
    )?);
    if let Some(ask) = storage::phone(app.handle())
        && manager.phone.set(ask).is_err()
    {
        log::warn!("the phone was already set");
    }
    timers::spawn(&manager);
    suspend::watch(&manager);
    if !app.manage(Shell { manager }) {
        log::warn!("the session manager was already set up");
    }
    web::open_windows(app)?;
    log::info!("Writer Aid started ({fence:?} build)");
    Ok(())
}

/// Forwards an event to the webview as `session`, `sync`, `picture` or `save-and-lock`.
fn emit(app: &AppHandle, event: &Event) {
    let sent = match event {
        Event::Session(status) => app.emit("session", status),
        Event::Sync(status) => app.emit("sync", status),
        Event::Picture(progress) => app.emit("picture", progress),
        Event::SaveAndLock => app.emit("save-and-lock", true),
    };
    if let Err(err) = sent {
        log::warn!("the UI could not be notified: {err}");
    }
}

/// The single entry point for every UI call (see `wa-api`); runs off the main thread.
#[tauri::command]
async fn call(app: AppHandle, request: Request) -> Result<Value, ApiError> {
    tauri::async_runtime::spawn_blocking(move || answer(&app, request))
        .await
        .map_err(|_err| ApiError::Unsupported("the call was interrupted".to_owned()))?
}

/// Answers one call: folder pickers, web pages, storage access and fingerprint unlock first,
/// then the session manager.
fn answer(app: &AppHandle, request: Request) -> Result<Value, ApiError> {
    if request.name == PickFolder::NAME {
        let call = wa_api::decode_args::<PickFolder>(&request)?;
        return wa_api::encode_reply::<PickFolder>(&folders::choose(app, &call.title)?);
    }
    if request.name == GetKeyboard::NAME {
        return keyboard::answer(app, &request);
    }
    if request.name == WriteClipboard::NAME {
        return clipboard::answer(app, &request);
    }
    if request.name == AskStorageAccess::NAME {
        return storage::answer(app, &request);
    }
    let manager = app
        .try_state::<Shell>()
        .map(|shell| Arc::clone(&shell.manager))
        .ok_or_else(|| ApiError::Unsupported("the app is still starting".to_owned()))?;
    let request = folders::prepare(app, request)?;
    if let Some(reply) = web::answer(app, &request)? {
        return Ok(reply);
    }
    if request.name == TakeShared::NAME {
        return share::answer(app, &manager, &request);
    }
    if request.name == PickImage::NAME {
        return pick_image::answer(app, &manager, &request);
    }
    if biometric::handles(&request.name) {
        return biometric::answer(app, &manager, request);
    }
    let (begin, forget) = (
        request.name == DropboxBegin::NAME || request.name == NextcloudBegin::NAME,
        request.name == ForgetVault::NAME || request.name == RecoverVault::NAME,
    );
    let reply = manager.handle(request)?;
    if begin {
        web::open_sign_in(app, &reply)?;
    }
    if forget {
        keystore::forget(app);
    }
    Ok(reply)
}

/// Locks when the app stays in the background (mobile only).
#[cfg(mobile)]
fn watch_background(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder.on_window_event(|window, event| {
        let Some(shell) = window.try_state::<Shell>() else {
            return;
        };
        if matches!(event, tauri::WindowEvent::Suspended) {
            shell.manager.backgrounded();
        } else if matches!(event, tauri::WindowEvent::Resumed) {
            shell.manager.foregrounded();
        }
    })
}

/// Desktops have no background state.
#[cfg(not(mobile))]
const fn watch_background(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
    builder
}
