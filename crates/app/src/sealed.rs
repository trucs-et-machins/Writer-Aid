//! The sealed inbox (ADR 0030): a capture written while the vault is locked is sealed to the
//! device's public inbox key, and filed at the next unlock. Answers `inbox.seal`,
//! `inbox.sealed` and `inbox.discard_damaged`.

mod discard;
pub(crate) mod drain;
pub(crate) mod files;
pub(crate) mod handover;
pub(crate) mod marks;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use wa_api::{
    ApiError, Call as _, Capture, DiscardDamaged, GetSealedInbox, Request, SealCapture, SealedInbox,
};
use wa_domain::{PageId, Timestamp};
use wa_vault::InboxKey;
use zeroize::{Zeroize as _, Zeroizing};

use crate::error::AppError;
use crate::paths::Paths;
use crate::session::{Inner, Session, SessionManager, on_vault, reply, secret};
use crate::shared::MAX_CHARS;

/// Most captures that may wait at once; the next is refused, never an older one dropped. Those
/// an unlock could not open do not count: no unlock would make room.
pub(crate) const MAX_WAITING: usize = 500;

/// Why a blank capture is refused.
pub(crate) const BLANK: &str = "a capture needs some text";
/// Why a capture above the text limit is refused.
pub(crate) const LONG: &str = "a capture can be at most 100000 characters";
/// Why a capture is refused when [`MAX_WAITING`] captures wait.
pub(crate) const FULL: &str =
    "500 captures wait for an unlock on this device: unlock to file them first";

/// What a capture file holds, sealed as JSON.
#[derive(Serialize, Deserialize)]
pub(crate) struct Payload {
    /// The captured text; its first line becomes the title.
    pub(crate) text: String,
    /// When the capture was sealed, in milliseconds.
    pub(crate) at: i64,
    /// Room for later fields; empty today.
    #[serde(default)]
    pub(crate) extra: Value,
}

impl Drop for Payload {
    fn drop(&mut self) {
        self.text.zeroize();
    }
}

/// Whether [`answer`] answers the call `name`.
pub(crate) fn answers(name: &str) -> bool {
    [
        SealCapture::NAME,
        GetSealedInbox::NAME,
        DiscardDamaged::NAME,
    ]
    .contains(&name)
}

/// Answers `inbox.seal` (the text is wiped from the request), `inbox.sealed` and
/// `inbox.discard_damaged`.
pub(crate) fn answer(manager: &SessionManager, request: Request) -> Result<Value, ApiError> {
    if request.name == SealCapture::NAME {
        return secret(request, |call: SealCapture| seal(manager, call));
    }
    if request.name == DiscardDamaged::NAME {
        return reply(&request, |DiscardDamaged| discard::damaged(manager));
    }
    reply(&request, |GetSealedInbox| Ok(status(manager)))
}

/// `inbox.seal`: files the capture at once while unlocked, seals it while locked, or while
/// the open generation lost to another re-key.
///
/// # Errors
/// [`ApiError::NoVault`] without a vault; [`ApiError::Locked`] while locked with no usable key
/// file; [`ApiError::Invalid`] for blank or long text, or a full inbox.
pub(crate) fn seal(manager: &SessionManager, call: SealCapture) -> Result<SealedInbox, AppError> {
    let text = Zeroizing::new(call.text);
    check_text(&text)?;
    let now = manager.clock.now();
    let mut inner = manager.lock();
    match inner.session.state() {
        wa_api::SessionState::NoVault => return Err(ApiError::NoVault.into()),
        wa_api::SessionState::Unlocked
            if handover::seal_if_lost(&inner, &manager.paths, &text, now)? => {},
        wa_api::SessionState::Unlocked => {
            let body = Capture {
                text: text.as_str().to_owned(),
            };
            on_vault(&mut inner, now, |open| {
                let request = Request::new(&body)?;
                open.workspace.handle(&request, now)
            })?;
        },
        wa_api::SessionState::Locked => seal_locked(&manager.paths, &text, now)?,
    }
    Ok(report(&manager.paths, &inner))
}

/// `inbox.sealed`: the counts, in every state.
pub(crate) fn status(manager: &SessionManager) -> SealedInbox {
    report(&manager.paths, &manager.lock())
}

/// The counts the UI shows, from the session already locked. Folders that cannot be read count
/// as empty, with a log line.
pub(crate) fn report(paths: &Paths, inner: &Inner) -> SealedInbox {
    let open = matches!(inner.session, Session::Unlocked(_));
    let tally = marks::tally(paths).unwrap_or_else(|err| {
        log::warn!("the sealed inbox could not be counted: {err}");
        marks::Tally::default()
    });
    let count = |captures: usize| u32::try_from(captures).unwrap_or(u32::MAX);
    SealedInbox {
        ready: open || files::read_key(paths).is_some(),
        waiting: count(tally.waiting),
        unreadable: count(tally.unreadable),
        damaged: count(tally.damaged),
    }
}

/// Seals `text` as a new capture file in the slot in use. Refused while locked with no usable
/// key file, or when [`MAX_WAITING`] captures already wait.
///
/// # Errors
/// [`ApiError::Locked`] without a key, [`ApiError::Invalid`] when full, and the errors of
/// sealing or writing the file.
pub(crate) fn seal_locked(paths: &Paths, text: &str, now: Timestamp) -> Result<(), AppError> {
    let key = files::read_key(paths).ok_or(ApiError::Locked)?;
    seal_into(paths, paths, &key, (text, now))?;
    log::info!("a capture was sealed while the vault is locked");
    Ok(())
}

/// Seals `text` with `key` as a new capture file of the slot `into`, if there is room.
fn seal_into(
    paths: &Paths,
    into: &Paths,
    key: &InboxKey,
    (text, now): (&str, Timestamp),
) -> Result<(), AppError> {
    if marks::tally(paths)?.waiting >= MAX_WAITING {
        return Err(AppError::invalid(FULL));
    }
    let id = PageId::random().map_err(|_err| AppError::unsupported("no randomness available"))?;
    let payload = Payload {
        text: text.to_owned(),
        at: now.millis(),
        extra: json!({}),
    };
    let payload = Zeroizing::new(serde_json::to_vec(&payload).map_err(|_err| AppError::Malformed)?);
    let sealed = key.seal(&id, payload.as_slice())?;
    Ok(files::write_new(&into.inbox(), &id, &sealed)?)
}

/// Refuses blank text and text over [`MAX_CHARS`]: nothing is cut.
pub(crate) fn check_text(text: &str) -> Result<(), AppError> {
    if text.trim().is_empty() {
        return Err(AppError::invalid(BLANK));
    }
    if text.chars().count() > MAX_CHARS {
        return Err(AppError::invalid(LONG));
    }
    Ok(())
}
