//! Choosing and connecting a sync place: the open form, what it holds, and its calls.
//!
//! Shared like [`Linking`], so no screen loses it. The browser sign-in to
//! Nextcloud is in [`nextcloud`].

pub mod nextcloud;
pub mod phone;
pub mod preview;

use leptos::prelude::{
    GetUntracked, RwSignal, Set, StoredValue, Update, provide_context, use_context,
};
use wa_api::{ApiError, ConnectWebDav, RemoteKind, SyncStatus};
use wa_domain::Timestamp;

use super::attempt::{Attempt, connected};
use super::{AppState, Linking};
use crate::platform::focus;

/// The class of the address field.
pub const ADDRESS: &str = "wa-connect__address";
/// The class of the user name or e-mail field.
pub const USER: &str = "wa-connect__user";
/// The class of the app password field.
pub const PASSWORD: &str = "wa-connect__password";

/// What the screens show of the choice and the WebDAV forms. The app password stays only
/// while its form shows and until it was used.
#[derive(Clone, Copy, Debug, Default)]
pub struct Connecting {
    /// The place whose form is open; `None` shows the list.
    pub choice: RwSignal<Option<RemoteKind>>,
    /// The place just left by "Move to another place…".
    pub moved_from: RwSignal<Option<RemoteKind>>,
    /// Whether Nextcloud is connected with an app password, not through the browser.
    pub by_password: RwSignal<bool>,
    /// The address as typed.
    pub address: RwSignal<String>,
    /// The user name or e-mail address.
    pub user: RwSignal<String>,
    /// The app password.
    pub password: RwSignal<String>,
    /// Whether what was typed was refused.
    pub refused: RwSignal<bool>,
    /// The Nextcloud page of the browser sign-in that waits.
    pub page: RwSignal<Option<String>>,
    /// Whether the browser could not be opened, so the address must be copied.
    pub unopened: RwSignal<bool>,
    /// When the browser sign-in ends, if it began since the app started.
    pub until: RwSignal<Option<Timestamp>>,
    /// Whether a question to Nextcloud is under way.
    pub asking: StoredValue<bool>,
    /// The running call, and why the last one failed.
    pub attempt: Attempt,
    /// A trip to Android's settings for a folder.
    pub phone: phone::PhoneFolder,
}

/// Provides this and the Dropbox sign-in for the whole app.
pub fn provide(app: AppState) {
    provide_context(Linking::default());
    let connecting = Connecting::default();
    provide_context(connecting);
    preview::show(&connecting, app);
}

/// The state from context, for component bodies. Without a provider (never in the app) it
/// makes a fresh one.
pub fn use_connecting() -> Connecting {
    use_context::<Connecting>().unwrap_or_else(|| {
        let connecting = Connecting::default();
        provide_context(connecting);
        connecting
    })
}

/// The class of the first field left empty, in the order they show.
pub fn first_empty(call: &ConnectWebDav) -> Option<&'static str> {
    let needs_address = call.service != RemoteKind::Koofr;
    if needs_address && call.address.is_empty() {
        Some(ADDRESS)
    } else if call.user.is_empty() {
        Some(USER)
    } else if call.password.is_empty() {
        Some(PASSWORD)
    } else {
        None
    }
}

impl Connecting {
    /// Opens the form of `place`, empty.
    pub fn open(self, place: RemoteKind) {
        self.settle();
        self.by_password.set(false);
        self.address.set(String::new());
        self.user.set(String::new());
        self.choice.set(Some(place));
    }

    /// Back to the list; a browser sign-in under way is dropped first, which shows the
    /// address again. The list gets the focus where the writer left it.
    pub fn leave(self, app: AppState) {
        if self.page.get_untracked().is_some() {
            nextcloud::cancel(&self, app);
            return;
        }
        self.settle();
        let left = self.choice.get_untracked();
        self.choice.set(None);
        if let Some(place) = left {
            focus::later(format!("#{}", button_id(place)));
        }
    }

    /// Forgets the app password. Every form calls it when it goes.
    pub fn forget_password(self) {
        self.password.set(String::new());
    }

    /// Between the browser sign-in to Nextcloud and its app password.
    pub fn use_password(self, on: bool) {
        self.settle();
        self.by_password.set(on);
        focus_field(ADDRESS);
    }

    /// Sends the typed address, user name and app password for `service`.
    pub fn connect(self, app: AppState, service: RemoteKind) {
        let typed = |field: RwSignal<String>| field.get_untracked().trim().to_owned();
        let call = ConnectWebDav {
            service,
            address: match service {
                RemoteKind::Nextcloud | RemoteKind::WebDav => typed(self.address),
                RemoteKind::Koofr | RemoteKind::Dropbox | RemoteKind::Folder | RemoteKind::None => {
                    String::new()
                },
            },
            user: typed(self.user),
            password: typed(self.password),
        };
        if let Some(field) = first_empty(&call) {
            focus_field(field);
            return;
        }
        self.refused.set(false);
        self.attempt.run(app, &call, move |status| match status {
            Ok(status) => self.finished(app, status),
            Err(error) => self.refuse(
                &error,
                if service == RemoteKind::Koofr {
                    PASSWORD
                } else {
                    ADDRESS
                },
            ),
        });
    }

    /// Clears the forms once a place is connected, and shows its status.
    pub fn finished(self, app: AppState, status: SyncStatus) {
        self.settle();
        self.address.set(String::new());
        self.user.set(String::new());
        nextcloud::show_page(&self, None);
        self.moved_from.set(None);
        self.choice.set(None);
        connected(app, status);
    }

    /// Marks the fields as refused when `error` is about what was typed, and focuses `field`.
    fn refuse(self, error: &ApiError, field: &'static str) {
        let invalid = matches!(error, ApiError::Invalid(_));
        self.refused.set(invalid);
        if invalid {
            focus_field(field);
        }
    }

    /// Drops the password, the refusal and the last error.
    fn settle(self) {
        self.forget_password();
        self.refused.set(false);
        self.attempt.error.set(None);
        self.phone.went.set(false);
    }
}

/// Focuses the input of the field with `class`.
pub fn focus_field(class: &'static str) {
    focus::later(format!(".{class} .wa-field__input"));
}

/// The id of the button that opens the form of `place`.
pub const fn button_id(place: RemoteKind) -> &'static str {
    match place {
        RemoteKind::Nextcloud => "wa-place-nextcloud",
        RemoteKind::Koofr => "wa-place-koofr",
        RemoteKind::Dropbox => "wa-place-dropbox",
        RemoteKind::Folder => "wa-place-folder",
        RemoteKind::WebDav => "wa-place-webdav",
        RemoteKind::None => "wa-place-none",
    }
}

/// Sets `signal` only if that changes it, so an error is not read out again and again.
fn set_new<T: PartialEq + Send + Sync + 'static>(signal: RwSignal<T>, value: T) {
    signal.maybe_update(|now| {
        let new = *now != value;
        *now = value;
        new
    });
}

#[cfg(test)]
mod tests {
    use wa_api::{ConnectWebDav, RemoteKind};

    use super::{ADDRESS, PASSWORD, USER, first_empty};

    #[test]
    fn the_first_empty_field_is_the_one_to_fill() {
        let call = |service, address: &str, user: &str, password: &str| ConnectWebDav {
            service,
            address: address.to_owned(),
            user: user.to_owned(),
            password: password.to_owned(),
        };
        let empty = |service| first_empty(&call(service, "", "", ""));
        assert_eq!(empty(RemoteKind::WebDav), Some(ADDRESS), "address first");
        assert_eq!(empty(RemoteKind::Koofr), Some(USER), "Koofr has one");
        let half = call(RemoteKind::Nextcloud, "cloud.example", "ana", "");
        assert_eq!(first_empty(&half), Some(PASSWORD), "then the password");
        let full = call(RemoteKind::Koofr, "", "ana@example.org", "secret");
        assert_eq!(first_empty(&full), None, "nothing missing");
    }
}
