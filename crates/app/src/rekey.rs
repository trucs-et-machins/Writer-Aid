//! Changing the passphrase (A) and re-keying the vault (B), from this device
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).
//!
//! A re-key stages the new vault in `v3/local/rekey/` and sends it to `v3/<new id>/`. From
//! format 2 it switches `v3/vault.json` and leaves the stub in `v2/`; from format 3 its
//! header goes to `v3/<new id>/vault.json` and the switch is the stub replacing the old
//! generation's header. Then the stage moves to the new slot and `v3/local/active` is
//! written last. The journal `v3/local/rekey.json` says how far it got, so a crash or a
//! lost connection is resumed or cancelled; older slots stay whole until removed on purpose.

mod change;
mod images;
mod journal;
mod old;
mod place;
mod run;
mod stage;
mod text;
mod words;

use serde_json::Value;
use wa_api::{
    ApiError, Call, CancelRekey, ChangePassphrase, ConfirmNewWords, ConfirmRemoveOldVault,
    GetNewWords, GetRekey, KeepOnlyMine, RekeyStatus, RekeyStep, RemoveOldVault, Request,
    ResumeRekey, StartRekey,
};
use wa_vault::Format;

pub(crate) use self::change::{change_passphrase, keep_only_mine};
pub(crate) use self::old::{after_round, remove_old};
pub(crate) use self::place::LOST;
pub(crate) use self::run::{cancel, resume, start};
pub(crate) use self::words::{confirm, words};
use crate::session::{SessionManager, reply, secret};
use crate::sync::rekeyed;

/// The first part of every call [`handle`] answers.
pub(crate) const PREFIX: &str = "rekey.";

/// Answers the `rekey.*` calls; those carrying a passphrase or words are wiped.
pub(crate) fn handle(manager: &SessionManager, request: Request) -> Result<Value, ApiError> {
    match request.name.as_str() {
        StartRekey::NAME => secret(request, |c| start(manager, c)),
        ResumeRekey::NAME => secret(request, |c| resume(manager, c)),
        ChangePassphrase::NAME => secret(request, |c| change_passphrase(manager, c)),
        KeepOnlyMine::NAME => secret(request, |c| keep_only_mine(manager, c)),
        ConfirmNewWords::NAME => secret(request, |c| confirm(manager, c)),
        GetRekey::NAME => reply(&request, |GetRekey| Ok(status(manager))),
        GetNewWords::NAME => words(manager),
        CancelRekey::NAME => reply(&request, |CancelRekey| cancel(manager)),
        RemoveOldVault::NAME => reply(&request, |RemoveOldVault| remove_old(manager, &[])),
        ConfirmRemoveOldVault::NAME => reply(&request, |c: ConfirmRemoveOldVault| {
            remove_old(manager, &c.acknowledge)
        }),
        _ => Err(ApiError::Invalid(format!("unknown call {}", request.name))),
    }
}

/// The vault a re-key from here is making, while its journal is kept: its slot here holds
/// a full copy, never only a staged header.
pub(crate) fn pending(paths: &crate::paths::Paths) -> Option<wa_domain::VaultId> {
    journal::load(paths).map(|journal| journal.vault_id)
}

/// How far a re-key running now got, and why it stopped.
#[derive(Clone, Debug, Default)]
pub(crate) struct Progress {
    /// Files sent.
    pub(crate) done: u32,
    /// Files to send.
    pub(crate) total: u32,
    /// Why it stopped, safe to show.
    pub(crate) problem: Option<String>,
}

/// `rekey.status`.
pub(crate) fn status(manager: &SessionManager) -> RekeyStatus {
    let paths = &manager.paths;
    let journal = journal::load(paths);
    let progress = manager.lock().rekey.clone();
    let step = match &journal {
        None => RekeyStep::Idle,
        Some(journal) if journal.words && journal::in_use(paths, journal) => RekeyStep::Words,
        Some(journal) if journal.switching || journal.words => RekeyStep::Finishing,
        Some(_copying) => RekeyStep::Copying,
    };
    let total = journal
        .as_ref()
        .map_or(progress.total, |journal| journal.total);
    RekeyStatus {
        step,
        done: progress.done.min(total),
        total,
        problem: progress.problem,
        rekeyed: paths.active() == Format::V3,
        old_folder: !paths.older().is_empty(),
        skipped_images: journal.as_ref().map_or(0, |journal| {
            u32::try_from(journal.skipped.len()).unwrap_or(u32::MAX)
        }),
        left_out: journal
            .as_ref()
            .map_or_default(|journal| stage::counts(&journal.left_out)),
        passphrases: rekeyed::local_header(paths).map_or(0, |header| {
            u32::try_from(header.passphrases()).unwrap_or(u32::MAX)
        }),
    }
}
