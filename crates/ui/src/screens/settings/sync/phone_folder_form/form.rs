//! What a folder form on the phone holds, and its calls.

use leptos::prelude::{GetUntracked, GetValue, RwSignal, Set, SetValue, StoredValue};
use wa_api::{
    AskStorageAccess, BrowseFolders, ConnectFolder, FolderView, GetStorageAccess, MakeFolder,
    StorageAccess,
};

use crate::backend;
use crate::state::attempt::{Attempt, connected};
use crate::state::{AppState, Connecting, use_app, use_connecting};

/// The folder's name offered for a new one.
const NEW_NAME: &str = "Writer Aid";

/// The state of one form.
#[derive(Clone, Copy, Debug)]
pub struct Form {
    /// Whether the phone's storage may be used; `None` until it answered.
    pub access: RwSignal<Option<StorageAccess>>,
    /// Whether the writer is back from Android's settings.
    pub returned: RwSignal<bool>,
    /// The folder looked at.
    pub view: RwSignal<Option<FolderView>>,
    /// Whether the name of a new folder is being typed.
    pub naming: RwSignal<bool>,
    /// That name.
    pub name: RwSignal<String>,
    /// The question about access.
    pub asking: Attempt,
    /// Opening Android's settings, apart so it never holds up that question.
    pub opening: Attempt,
    /// Looking into or making a folder.
    pub looking: Attempt,
    /// The folder asked for last, for "Try again".
    pub wanted: StoredValue<Option<String>>,
    /// How many folders were shown.
    pub shown: StoredValue<u32>,
    /// The app.
    pub app: StoredValue<AppState>,
    /// The app-wide choosing, which outlives the form.
    pub choosing: StoredValue<Connecting>,
}

impl Form {
    /// A form that knows nothing yet; call it in a component body.
    pub fn open() -> Self {
        Self {
            access: RwSignal::new(None),
            returned: RwSignal::new(false),
            view: RwSignal::new(None),
            naming: RwSignal::new(false),
            name: RwSignal::new(NEW_NAME.to_owned()),
            asking: Attempt::default(),
            opening: Attempt::default(),
            looking: Attempt::default(),
            wanted: StoredValue::new(None),
            shown: StoredValue::new(0),
            app: StoredValue::new(use_app()),
            choosing: StoredValue::new(use_connecting()),
        }
    }

    /// The app-wide choosing.
    pub fn connecting(self) -> Connecting {
        self.choosing.get_value()
    }

    /// Whether the writer left from this form for Android's settings.
    pub fn went(self) -> bool {
        self.connecting().phone.went.get_untracked()
    }

    /// Asks about access as the form appears.
    pub fn start(self) {
        self.returned.set(self.went());
        self.check();
    }

    /// Asks again once the writer is on screen again.
    pub fn returned_to_app(self) {
        self.returned.set(self.went());
        self.check();
    }

    /// Asks about access; with access it looks into the folder shown, or the top.
    pub fn check(self) {
        self.asking
            .run(self.app.get_value(), &GetStorageAccess, move |reply| {
                let Ok(access) = reply else { return };
                if self.gone() {
                    return;
                }
                self.access.set(Some(access));
                if matches!(access, StorageAccess::On | StorageAccess::NotNeeded) {
                    self.go(self.here());
                } else {
                    self.view.set(None);
                }
            });
    }

    /// Opens Android's screen for the permission.
    pub fn open_settings(self) {
        self.connecting().phone.went.set(true);
        self.returned.set(false);
        self.opening
            .run(self.app.get_value(), &AskStorageAccess, |_reply| {});
    }

    /// Looks into the folder at `path` (`None`: the top).
    pub fn go(self, path: Option<String>) {
        self.wanted.set_value(path.clone());
        let call = BrowseFolders { path };
        self.looking.run(self.app.get_value(), &call, move |reply| {
            self.answered(reply.ok());
        });
    }

    /// Looks again into the folder asked for last.
    pub fn retry(self) {
        self.go(self.wanted.get_value());
    }

    /// Makes the typed folder inside the one at `inside` and opens it.
    pub fn make(self, inside: String) {
        let name = self.name.get_untracked().trim().to_owned();
        if name.is_empty() {
            return;
        }
        let call = MakeFolder { inside, name };
        self.looking.run(self.app.get_value(), &call, move |reply| {
            self.answered(reply.ok());
        });
    }

    /// Makes the folder at `path` the sync place.
    pub fn use_folder(self, path: String) {
        let (app, connecting) = (self.app.get_value(), self.connecting());
        connecting
            .attempt
            .run(app, &ConnectFolder { path }, move |reply| match reply {
                Ok(status) => {
                    connecting.phone.went.set(false);
                    connecting.choice.set(None);
                    connecting.moved_from.set(None);
                    connected(app, status);
                },
                Err(_why) if !self.gone() => self.check(),
                Err(_why) => {},
            });
    }

    /// Shows a folder; after a failure, asks whether access is still on.
    fn answered(self, view: Option<FolderView>) {
        if self.gone() {
            return;
        }
        match view {
            Some(view) => {
                let old = self.view.get_untracked();
                if old.as_ref() != Some(&view) {
                    if old.map(|old| old.here) != Some(view.here.clone()) {
                        self.naming.set(self.preview_naming());
                        self.name.set(NEW_NAME.to_owned());
                    }
                    self.view.set(Some(view));
                }
            },
            None => self.still_allowed(),
        }
    }

    /// Goes back to the explanation if access went off; the error stays otherwise.
    fn still_allowed(self) {
        self.asking
            .run(self.app.get_value(), &GetStorageAccess, move |reply| {
                if let Ok(access @ (StorageAccess::Off | StorageAccess::TooOld)) = reply {
                    self.view.set(None);
                    self.access.set(Some(access));
                }
            });
    }

    /// Whether the form left the screen while a call ran.
    fn gone(self) -> bool {
        self.access.try_get_untracked().is_none()
    }

    /// Whether the demo's `?place=phone-new` opens the name field.
    fn preview_naming(self) -> bool {
        backend::preview_place().as_deref() == Some("phone-new")
            && self.view.get_untracked().is_none()
    }

    /// The path of the folder shown.
    fn here(self) -> Option<String> {
        self.view.get_untracked()?.here.path
    }
}
