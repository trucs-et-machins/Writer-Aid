//! `keyboard.current`: which keyboard is in use, through `KeyboardPlugin.kt` (Android, WB-11).
//!
//! Only Rust calls the plugin. Desktops have no keyboard app to tell of: `None`.

use serde_json::Value;
use tauri::AppHandle;
use wa_api::{ApiError, GetKeyboard, Request};

use crate::session::reply;

#[cfg(target_os = "android")]
use self::android::current;
#[cfg(target_os = "android")]
pub(super) use self::android::install;
#[cfg(not(target_os = "android"))]
use self::desktop::current;
#[cfg(not(target_os = "android"))]
pub(super) use self::desktop::install;

/// Answers `keyboard.current`.
pub(super) fn answer(app: &AppHandle, request: &Request) -> Result<Value, ApiError> {
    reply(request, |GetKeyboard| Ok(current(app)))
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use tauri::{AppHandle, Wry};
    use wa_api::Keyboard;

    /// No plugin to install.
    pub(in crate::shell) const fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder
    }

    /// Nothing to tell.
    pub(super) const fn current(_app: &AppHandle) -> Option<Keyboard> {
        None
    }
}

#[cfg(target_os = "android")]
mod android {
    use serde::Deserialize;
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager as _, Wry};
    use wa_api::Keyboard;

    /// The registered Kotlin plugin.
    struct Ime(PluginHandle<Wry>);

    /// What `KeyboardPlugin.current` answers.
    #[derive(Deserialize)]
    struct Found {
        keyboard: Option<Keyboard>,
    }

    /// Registers `KeyboardPlugin.kt` as the plugin `keyboard`.
    pub(in crate::shell) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        let plugin = tauri::plugin::Builder::<Wry, ()>::new("keyboard")
            .setup(|app, api| {
                let handle = api.register_android_plugin("dev.writeraid.app", "KeyboardPlugin")?;
                if !app.manage(Ime(handle)) {
                    log::warn!("the keyboard plugin was already set up");
                }
                Ok(())
            })
            .build();
        builder.plugin(plugin)
    }

    /// The keyboard in use, if the system says.
    pub(super) fn current(app: &AppHandle) -> Option<Keyboard> {
        let ime = app.try_state::<Ime>()?;
        match ime.0.run_mobile_plugin::<Found>("current", ()) {
            Ok(found) => found.keyboard,
            Err(_err) => {
                log::warn!("the keyboard in use could not be read");
                None
            },
        }
    }
}
