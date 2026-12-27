//! Demo answers to the sealed inbox (ADR 0030): `inbox.seal`, `inbox.sealed` and
//! `inbox.discard_damaged`.
//!
//! Locked, a capture waits in memory and is filed at the unlock, as the app does. `?sealed`
//! starts locked with two waiting; `?sealed=unreadable` also keeps one damaged after the unlock,
//! and shows it at once in a demo that starts unlocked.

use serde_json::Value;
use wa_api::{
    ApiError, Call as _, Capture, DiscardDamaged, GetSealedInbox, Request, SealCapture,
    SealedInbox, SessionState, decode_args, encode_reply,
};
use wa_domain::Timestamp;

use super::Demo;

/// Most captures that may wait for an unlock; the next is refused, never an older one dropped.
const MAX_WAITING: usize = 500;
/// The longest capture, in characters.
const MAX_CHARS: usize = 100_000;

/// Answers `request` if it is a sealed-inbox call; `None` otherwise.
pub fn answer(
    demo: &mut Demo,
    request: &Request,
    now: Timestamp,
) -> Option<Result<Value, ApiError>> {
    match request.name.as_str() {
        SealCapture::NAME => Some(seal(demo, request, now)),
        GetSealedInbox::NAME => Some(encode_reply::<GetSealedInbox>(&counts(demo))),
        DiscardDamaged::NAME => Some(discard(demo)),
        _ => None,
    }
}

/// The counts the demo shows: a capture can be sealed unless there is no vault.
fn counts(demo: &Demo) -> SealedInbox {
    SealedInbox {
        ready: demo.session != SessionState::NoVault,
        waiting: u32::try_from(demo.sealed.len()).unwrap_or(u32::MAX),
        unreadable: demo.unreadable,
        damaged: demo.unreadable,
    }
}

/// Removes the damaged captures, as an open vault does.
fn discard(demo: &mut Demo) -> Result<Value, ApiError> {
    match demo.session {
        SessionState::Unlocked => demo.unreadable = 0,
        SessionState::Locked => return Err(ApiError::Locked),
        SessionState::NoVault => return Err(ApiError::NoVault),
    }
    encode_reply::<DiscardDamaged>(&counts(demo))
}

fn seal(demo: &mut Demo, request: &Request, now: Timestamp) -> Result<Value, ApiError> {
    let call = decode_args::<SealCapture>(request)?;
    if demo.session == SessionState::NoVault {
        return Err(ApiError::NoVault);
    }
    if call.text.trim().is_empty() {
        return Err(ApiError::Invalid("the capture is empty".to_owned()));
    }
    if call.text.chars().count() > MAX_CHARS {
        return Err(ApiError::Invalid(
            "the capture is longer than 100 000 characters".to_owned(),
        ));
    }
    if demo.session == SessionState::Unlocked {
        file(demo, call.text, now)?;
    } else {
        if demo.sealed.len() >= MAX_WAITING {
            return Err(ApiError::Invalid(
                "500 captures already wait for an unlock: unlock to file them first".to_owned(),
            ));
        }
        demo.sealed.push(call.text);
    }
    encode_reply::<SealCapture>(&counts(demo))
}

/// Files one capture in the demo inbox, as an open vault does.
fn file(demo: &mut Demo, text: String, now: Timestamp) -> Result<(), ApiError> {
    let request = Request::new(&Capture { text })?;
    demo.workspace
        .as_mut()
        .ok_or_else(|| ApiError::Storage("the demo world could not be built".to_owned()))?
        .handle(&request, now)
        .map(|_reply| ())
}

/// Files the captures that waited while locked; the unlock does this for the real vault.
pub fn file_waiting(demo: &mut Demo, now: Timestamp) {
    for text in std::mem::take(&mut demo.sealed) {
        let _filed = file(demo, text, now);
    }
}

/// The captures and unreadable count a fresh demo starts with: `?sealed` while locked.
pub fn starting(session: SessionState) -> (Vec<String>, u32) {
    let search = crate::start::search();
    let asked = crate::start::pairs(&search).find(|(key, _value)| *key == "sealed");
    match (asked, session) {
        (Some((_key, value)), SessionState::Locked) => {
            let waiting = ["A line about the harbour", "A name for the marsh"];
            let unreadable = u32::from(value == "unreadable");
            (
                waiting.iter().map(|text| (*text).to_owned()).collect(),
                unreadable,
            )
        },
        (Some((_key, "unreadable")), SessionState::Unlocked) => (Vec::new(), 1),
        _ => (Vec::new(), 0),
    }
}
