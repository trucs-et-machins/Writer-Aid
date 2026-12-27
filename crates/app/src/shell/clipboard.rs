//! `clipboard.write`: text on the system clipboard, marked as sensitive (ADR 0034).
//!
//! | System | The mark | Who skips it |
//! |---|---|---|
//! | Linux | `x-kde-passwordManagerHint` = `secret` | KDE's clipboard history, some others |
//! | Windows | the three "keep out" clipboard formats | Windows clipboard history and cloud |
//! | macOS | `org.nspasteboard.ConcealedType` | clipboard managers that follow it |
//! | Android | `ClipDescription.EXTRA_IS_SENSITIVE` | the preview; histories may ignore it |

use serde_json::Value;
use tauri::AppHandle;
use wa_api::{ApiError, Request, WriteClipboard};

use crate::error::AppError;
use crate::session::reply;

#[cfg(target_os = "android")]
pub(super) use self::android::install;
#[cfg(target_os = "android")]
use self::android::write;
#[cfg(any(windows, target_os = "macos"))]
use self::desktop::write;
#[cfg(target_os = "linux")]
use self::linux::write;

/// Answers `clipboard.write`.
pub(super) fn answer(app: &AppHandle, request: &Request) -> Result<Value, ApiError> {
    reply(request, |call: WriteClipboard| {
        write(app, call).map_err(|()| AppError::unsupported("the clipboard could not be used"))
    })
}

/// No plugin to install.
#[cfg(not(target_os = "android"))]
pub(super) const fn install(builder: tauri::Builder<tauri::Wry>) -> tauri::Builder<tauri::Wry> {
    builder
}

#[cfg(target_os = "linux")]
mod linux {
    use std::sync::mpsc;
    use std::time::Duration;

    use gtk::gdk::{Atom, SELECTION_CLIPBOARD};
    use gtk::{Clipboard, SelectionData, TargetEntry, TargetFlags};
    use tauri::AppHandle;
    use wa_api::WriteClipboard;

    /// What Klipper reads before it keeps a copy; `secret` tells it not to.
    const HINT: &str = "x-kde-passwordManagerHint";
    /// The targets that carry the plain text.
    const TEXT: [&str; 4] = [
        "text/plain;charset=utf-8",
        "UTF8_STRING",
        "text/plain",
        "STRING",
    ];
    const HTML: &str = "text/html";
    /// Tells readers of the bare fragment its encoding, as `WebKitGTK` does.
    const CHARSET: &str = r#"<meta http-equiv="content-type" content="text/html; charset=utf-8">"#;
    /// How long the main thread may take.
    const WAIT: Duration = Duration::from_secs(2);

    /// Which form of the copy a target asks for.
    const AS_TEXT: u32 = 0;
    const AS_HTML: u32 = 1;
    const AS_HINT: u32 = 2;

    /// Offers the text from this process, on X11 and Wayland; GTK lives on the main thread.
    pub(super) fn write(app: &AppHandle, call: WriteClipboard) -> Result<(), ()> {
        let (tell, told) = mpsc::channel();
        app.run_on_main_thread(move || {
            let _sent: Result<(), mpsc::SendError<bool>> = tell.send(offer(call));
        })
        .map_err(|_err| ())?;
        let done = told.recv_timeout(WAIT).unwrap_or(false);
        done.then_some(()).ok_or(())
    }

    fn offer(call: WriteClipboard) -> bool {
        let entry = |name: &str, info| TargetEntry::new(name, TargetFlags::empty(), info);
        let mut targets: Vec<TargetEntry> = TEXT.iter().map(|name| entry(name, AS_TEXT)).collect();
        if call.html.is_some() {
            targets.push(entry(HTML, AS_HTML));
        }
        targets.push(entry(HINT, AS_HINT));
        let html = call.html.map(|html| format!("{CHARSET}{html}"));
        let text = call.text;
        Clipboard::get(&SELECTION_CLIPBOARD).set_with_data(
            &targets,
            move |_clipboard, asked: &SelectionData, info| match info {
                AS_HTML => {
                    let html = html.as_deref().unwrap_or_default();
                    asked.set(&Atom::intern(HTML), 8, html.as_bytes());
                },
                AS_HINT => asked.set(&Atom::intern(HINT), 8, b"secret"),
                _ => {
                    let _set = asked.set_text(&text);
                },
            },
        )
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod desktop {
    use arboard::Clipboard;
    #[cfg(target_os = "macos")]
    use arboard::SetExtApple as _;
    #[cfg(windows)]
    use arboard::SetExtWindows as _;
    use tauri::AppHandle;
    use wa_api::WriteClipboard;

    /// Writes with every "keep out" mark the system knows.
    pub(super) fn write(_app: &AppHandle, call: WriteClipboard) -> Result<(), ()> {
        let mut clipboard = Clipboard::new().map_err(|_err| ())?;
        let set = clipboard.set().exclude_from_history();
        #[cfg(windows)]
        let set = set.exclude_from_cloud().exclude_from_monitoring();
        let WriteClipboard { text, html } = call;
        match html {
            Some(html) => set.html(html, Some(text)),
            None => set.text(text),
        }
        .map_err(|_err| ())
    }
}

#[cfg(target_os = "android")]
mod android {
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager as _, Wry};
    use wa_api::WriteClipboard;

    /// The registered Kotlin plugin.
    struct Clip(PluginHandle<Wry>);

    /// Registers `ClipPlugin.kt` as the plugin `clip`.
    pub(in crate::shell) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        let plugin = tauri::plugin::Builder::<Wry, ()>::new("clip")
            .setup(|app, api| {
                let handle = api.register_android_plugin("dev.writeraid.app", "ClipPlugin")?;
                if !app.manage(Clip(handle)) {
                    log::warn!("the clip plugin was already set up");
                }
                Ok(())
            })
            .build();
        builder.plugin(plugin)
    }

    /// Hands the copy to Android, marked sensitive.
    pub(super) fn write(app: &AppHandle, call: WriteClipboard) -> Result<(), ()> {
        let clip = app.try_state::<Clip>().ok_or(())?;
        clip.0
            .run_mobile_plugin::<serde_json::Value>("write", call)
            .map(|_done| ())
            .map_err(|_err| ())
    }
}
