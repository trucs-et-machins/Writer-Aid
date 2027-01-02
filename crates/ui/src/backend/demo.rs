//! The browser demo host (feature `demo`): the synthetic workspace in memory, plus a fake
//! session, device settings and sync status, so every screen works without the app.
//!
//! The session starts unlocked; `?locked` starts it locked and `?novault` with no vault.
//! `?join=form|empty|cut|found` shows a join: its form, a remote without a vault, one cut
//! short, or the vault just found; `?join=code` waits for the code. Unlocked: `?join=lost`
//! must link Dropbox again, `?join=paused` shows sync stopped at an empty location (and
//! `?join=gone` the same during a join). `?others` shows a place that also holds a vault of
//! another version of the app, `?failed` a file the last sync could not read, `?conflicts`
//! the demo book's copy of a pin to settle (without it, the demo lists and counts none).
//! `?place=` shows a state of the sync places (see [`webdav`], and [`phone_folder`] for
//! `phone…`), alone or with `?join=`.
//! `?fingerprint[=on]` offers fingerprint unlock; `?shared` holds shared text; [`rekey`],
//! [`sealed`], [`trash`], [`cuts`] and [`revised`] have their own. Any passphrase unlocks.

pub mod address;
pub mod cuts;
pub mod device;
pub mod export;
pub mod fingerprint;
pub mod phone_folder;
pub mod picture;
pub mod rekey;
pub mod revised;
pub mod sealed;
pub mod settings;
pub mod shared;
pub mod trash;
pub mod vault;
pub mod webdav;

pub use self::address::{phone_folders, preview, preview_app_key, preview_place};

use core::future::ready;
use std::cell::RefCell;

use serde_json::Value;
use wa_api::{ApiError, DropboxStart, NextcloudStart, Request, SessionState, Settings, SyncStatus};
use wa_domain::Timestamp;
use wa_workspace::{MemoryStore, Workspace};

use self::address::{flag, start_session};
use super::LocalFuture;
use crate::clock;

/// The demo's whole world: what the app and the vault would hold.
#[derive(Debug)]
pub struct Demo {
    /// The synthetic vault content; `None` if it could not be built.
    workspace: Option<Workspace<MemoryStore>>,
    /// Lifecycle of the fake vault.
    session: SessionState,
    /// This "device's" preferences.
    settings: Settings,
    /// The faked sync remote.
    sync: SyncStatus,
    /// Whether the faked remote holds no vault, so joining is refused.
    empty_remote: bool,
    /// The fake Dropbox sign-in waiting for its code.
    pending: Option<DropboxStart>,
    /// The fake Nextcloud sign-in, and how many more times it answers "not yet".
    nextcloud: Option<(NextcloudStart, u32)>,
    /// Fingerprint unlock: `None` hidden (desktop), else whether it is on.
    fingerprint: Option<bool>,
    /// The faked re-key.
    rekey: wa_api::RekeyStatus,
    /// The faked phone's folders and permission.
    phone: phone_folder::Phone,
    /// Captures sealed while locked, filed at the unlock (see [`sealed`]).
    sealed: Vec<String>,
    /// Sealed captures the faked last unlock could not open.
    unreadable: u32,
}

thread_local! {
    static DEMO: RefCell<Option<Demo>> = const { RefCell::new(None) };
}

/// Answers one request from the demo world, building it on first use.
pub fn send(request: &Request) -> LocalFuture<Result<Value, ApiError>> {
    let now = clock::now();
    Box::pin(ready(DEMO.with(|cell| {
        let mut slot = cell
            .try_borrow_mut()
            .map_err(|_err| ApiError::Storage("the demo is busy".to_owned()))?;
        slot.get_or_insert_with(|| Demo::new(now))
            .handle(request, now)
    })))
}

/// Said before the words of a written export: the demo writes no files.
pub const EXPORT_NOTE: &str = "Demo: no files were written. In the app: ";

/// The browser demo has no native folder picker.
pub const fn has_folder_picker() -> bool {
    false
}

/// The browser demo has no native folder picker: always `None`.
pub fn pick_folder(_title: &str) -> LocalFuture<Option<String>> {
    Box::pin(ready(None))
}

impl Demo {
    fn new(now: Timestamp) -> Self {
        let session = start_session();
        let preview = preview();
        let mut workspace = Workspace::demo(MemoryStore::default(), now).ok();
        if flag("asked")
            && let Some(world) = workspace.as_mut()
        {
            let _shown_anyway = world.devices().demo_asked(now);
        }
        trash::fill(workspace.as_mut(), now);
        cuts::fill(workspace.as_mut(), now);
        revised::fill(workspace.as_mut(), now);
        if rekey::after()
            && let Some(world) = workspace.as_mut()
        {
            world.devices().demo_rekeyed();
        }
        let (sealed, unreadable) = sealed::starting(session);
        let conflicts = device::conflicts(workspace.as_ref().filter(|_| flag("conflicts")));
        Self {
            workspace,
            sealed,
            unreadable,
            sync: SyncStatus {
                conflicts,
                other_versions: flag("others"),
                failed_files: if flag("failed") {
                    vec!["pages/0000000000000000000000000z.wa".to_owned()]
                } else {
                    Vec::new()
                },
                ..webdav::starting(preview_place().as_deref(), preview.as_deref(), now)
                    .unwrap_or_else(|| device::starting_sync(session, preview.as_deref(), now))
            },
            nextcloud: webdav::waiting(preview_place().as_deref()),
            pending: (preview.as_deref() == Some("code")).then(|| device::sign_in("preview")),
            empty_remote: preview.as_deref() == Some("empty"),
            session,
            fingerprint: fingerprint::starting(),
            rekey: rekey::starting(),
            phone: phone_folder::Phone::starting(preview_place().as_deref()),
            settings: settings::starting(),
        }
    }

    fn handle(&mut self, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
        if let Some(reply) = vault::answer(self, request) {
            return reply;
        }
        if let Some(reply) = phone_folder::answer(self, request, now) {
            return reply;
        }
        if let Some(reply) = device::answer(self, request, now) {
            return reply;
        }
        if let Some(reply) = webdav::answer(self, request, now) {
            return reply;
        }
        if let Some(reply) = fingerprint::answer(self, request) {
            return reply;
        }
        if let Some(reply) = picture::answer(request) {
            return reply;
        }
        if let Some(reply) = rekey::answer(self, request) {
            return reply;
        }
        if let Some(reply) = shared::answer(self, request) {
            return reply;
        }
        if let Some(reply) = sealed::answer(self, request, now) {
            return reply;
        }
        match self.session {
            SessionState::Unlocked => {},
            SessionState::Locked => return Err(ApiError::Locked),
            SessionState::NoVault => return Err(ApiError::NoVault),
        }
        let reply = self
            .workspace
            .as_mut()
            .ok_or_else(|| ApiError::Storage("the demo world could not be built".to_owned()))?
            .handle(request, now);
        picture::shape(request, reply)
    }
}
