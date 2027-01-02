//! The phone's "all files access" and storages, through `StoragePlugin.kt` (Android,
//! ADR 0042): the `status` behind `folder.access`, and the `folder.ask_access` call.
//!
//! Only Rust calls the plugin. Desktops need no permission and have no plugin.

#[cfg(any(target_os = "android", test))]
mod patience;

use serde_json::Value;
use tauri::AppHandle;
use wa_api::{ApiError, AskStorageAccess, Request};

use crate::session::reply;

#[cfg(target_os = "android")]
use self::android::ask_access;
#[cfg(target_os = "android")]
pub(super) use self::android::{install, phone};
#[cfg(not(target_os = "android"))]
use self::desktop::ask_access;
#[cfg(not(target_os = "android"))]
pub(super) use self::desktop::{install, phone};

/// Answers `folder.ask_access`.
pub(super) fn answer(app: &AppHandle, request: &Request) -> Result<Value, ApiError> {
    reply(request, |AskStorageAccess| ask_access(app))
}

#[cfg(not(target_os = "android"))]
mod desktop {
    use tauri::{AppHandle, Wry};

    use crate::error::AppError;
    use crate::phone::AskPhone;

    /// No plugin to install.
    pub(in crate::shell) const fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder
    }

    /// No phone to ask.
    pub(in crate::shell) const fn phone(_app: &AppHandle) -> Option<AskPhone> {
        None
    }

    /// There is no such screen.
    pub(super) fn ask_access(_app: &AppHandle) -> Result<(), AppError> {
        Err(AppError::unsupported("a computer needs no such access"))
    }
}

#[cfg(target_os = "android")]
mod android {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::Duration;

    use serde::Deserialize;
    use serde_json::Value;
    use tauri::plugin::PluginHandle;
    use tauri::{AppHandle, Manager as _, Wry};
    use wa_api::StorageAccess;

    use super::patience::Patience;
    use crate::error::AppError;
    use crate::phone::{AskPhone, Storage, Volume};

    /// How long the phone may take to answer.
    const WAIT: Duration = Duration::from_secs(3);

    /// The registered Kotlin plugin.
    struct Shared(PluginHandle<Wry>);

    /// What `StoragePlugin.status` answers.
    #[derive(Deserialize)]
    struct Status {
        access: StorageAccess,
        volumes: Vec<Found>,
    }

    /// One storage of that answer.
    #[derive(Deserialize)]
    struct Found {
        path: PathBuf,
        name: String,
        removable: bool,
    }

    /// Registers `StoragePlugin.kt` as the plugin `storage`.
    pub(in crate::shell) fn install(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        let plugin = tauri::plugin::Builder::<Wry, ()>::new("storage")
            .setup(|app, api| {
                let handle = api.register_android_plugin("dev.writeraid.app", "StoragePlugin")?;
                if !app.manage(Shared(handle)) {
                    log::warn!("the storage plugin was already set up");
                }
                Ok(())
            })
            .build();
        builder.plugin(plugin)
    }

    /// Asks the phone, giving up after [`WAIT`].
    pub(in crate::shell) fn phone(app: &AppHandle) -> Option<AskPhone> {
        let app = app.clone();
        let patience = Patience::new(WAIT);
        Some(Arc::new(move || {
            let app = app.clone();
            patience.ask(move || status(&app))
        }))
    }

    /// One answer of the plugin. Blocks until Android's main thread answers.
    fn status(app: &AppHandle) -> Option<Storage> {
        let plugin = app.try_state::<Shared>()?;
        let Ok(found) = plugin.0.run_mobile_plugin::<Status>("status", ()) else {
            log::warn!("the storage access could not be read");
            return None;
        };
        let volumes = found.volumes.into_iter().map(|volume| Volume {
            path: volume.path,
            name: volume.name,
            removable: volume.removable,
        });
        Some(Storage {
            access: found.access,
            volumes: volumes.collect(),
        })
    }

    /// Opens Android's "All files access" screen.
    pub(super) fn ask_access(app: &AppHandle) -> Result<(), AppError> {
        let refused = || AppError::unsupported("that screen could not be opened");
        let plugin = app.try_state::<Shared>().ok_or_else(refused)?;
        plugin
            .0
            .run_mobile_plugin::<Value>("ask", ())
            .map(|_done| ())
            .map_err(|_err| refused())
    }
}
