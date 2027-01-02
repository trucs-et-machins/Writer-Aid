//! The states of the forms that the demo's `?place=` shows; nothing in the app.

use leptos::prelude::Set;
use wa_api::RemoteKind;

use super::super::AppState;
use super::{Connecting, nextcloud};

/// Fills the form or opens the state that the demo's `?place=` asks for.
pub fn show(connecting: &Connecting, app: AppState) {
    let fill = |address: &str, user: &str| {
        connecting.address.set(address.to_owned());
        connecting.user.set(user.to_owned());
        connecting.password.set("demo-demo-demo".to_owned());
    };
    match crate::backend::preview_place().as_deref() {
        Some("nextcloud") => {
            connecting.open(RemoteKind::Nextcloud);
            connecting.address.set("cloud.example.org".to_owned());
        },
        Some("password") => {
            connecting.open(RemoteKind::Nextcloud);
            connecting.by_password.set(true);
            fill("cloud.example.org", "ana");
        },
        Some("koofr") => {
            connecting.open(RemoteKind::Koofr);
            fill("", "ana@example.org");
        },
        Some("dropbox") => connecting.open(RemoteKind::Dropbox),
        Some("folder") => connecting.open(RemoteKind::Folder),
        Some("phone-ask" | "phone-old" | "phone-browse" | "phone-folder" | "phone-new") => {
            connecting.open(RemoteKind::Folder);
        },
        Some("phone-still-off") => {
            connecting.open(RemoteKind::Folder);
            connecting.phone.went.set(true);
        },
        Some("refused") => {
            connecting.open(RemoteKind::WebDav);
            fill("https://files.example.org/dav", "ana");
            connecting.connect(app, RemoteKind::WebDav);
        },
        Some("waiting") => nextcloud::start_clock(connecting),
        Some(_) | None => {},
    }
}
