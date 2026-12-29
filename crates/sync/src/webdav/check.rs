//! The connect test: does this service refuse to overwrite a version it was not told about?

use std::time::Duration;

use super::write::{ASIDE, discard, make_folder, overwrite, random_name};
use super::{Account, Carry, WebDavRemote, Writing, reply, xml};
use crate::error::SyncError;
use crate::http::Http;
use crate::remote::{Expect, Remote as _};

/// Nothing answers WebDAV at the address.
const NO_FILES: &str =
    "that address has no files to sync with. Check it on the service's help page for WebDAV";
/// Bytes of the upload that is broken off, more than a server keeps in its first buffer.
const CUT: usize = 48 * 1024;

/// Makes the folder "Writer Aid" at `account` and tests the service with small files in it,
/// removed afterwards. Answers how files must be written there.
///
/// # Errors
/// `Unsafe` when it can overwrite a newer version without telling; `Auth`, `Address`,
/// `Certificate`, `Offline` or `Full` when it could not be tested.
pub fn check<H: Http>(http: H, account: &Account, device: &str) -> Result<Writing, SyncError> {
    tested(&mut WebDavRemote::new(
        http,
        account.copy(),
        Writing::Aside,
        device,
    ))
}

/// Runs the test and answers the first way of writing that passes.
pub(super) fn tested<H: Http>(at: &mut WebDavRemote<H>) -> Result<Writing, SyncError> {
    is_webdav(at)?;
    make_folder(at, "")?;
    make_folder(at, ASIDE)?;
    for writing in [Writing::Aside, Writing::Direct] {
        at.writing = writing;
        let file = format!("{ASIDE}/{}-{}", at.device, random_name()?);
        let passed = trial(at, &file);
        discard(at, &file);
        if passed? {
            return Ok(writing);
        }
    }
    Err(SyncError::Unsafe)
}

/// Whether the address itself is a folder of a WebDAV service that lets us in.
fn is_webdav<H: Http>(at: &mut WebDavRemote<H>) -> Result<(), SyncError> {
    let url = at.client.account().address().url("");
    let carry = Carry {
        headers: &[
            ("Depth", "0"),
            ("Content-Type", "application/xml; charset=utf-8"),
        ],
        body: xml::ASK,
        ..Carry::default()
    };
    let reply = at.client.send_to("PROPFIND", &url, &carry)?;
    match reply::check(reply, "") {
        Ok(reply) if reply.status == 207 => xml::entries(&reply.body).map(|_entries| ()),
        Err(err @ (SyncError::Auth | SyncError::Offline(_))) => Err(err),
        Ok(_) | Err(_) => Err(SyncError::Address(NO_FILES)),
    }
}

/// One way of writing, tried on `file`. `Ok(false)` when the service does not keep to it.
pub(super) fn trial<H: Http>(at: &mut WebDavRemote<H>, file: &str) -> Result<bool, SyncError> {
    let Some(first) = done(at.put(file, b"one", &Expect::Absent))? else {
        return Ok(false);
    };
    let wrong = Expect::Rev(format!("{first}0"));
    for expect in [Expect::Absent, wrong] {
        if !conflicts(at.put(file, b"two", &expect))? || !holds(at, file, b"one")? {
            return Ok(false);
        }
    }
    let Some(second) = done(at.put(file, b"six", &Expect::Rev(first.clone())))? else {
        return Ok(false);
    };
    if second == first || !lists(at, file, &second)? {
        return Ok(false);
    }
    if at.writing == Writing::Direct && !survives_a_cut(at, file, second.clone())? {
        return Ok(false);
    }
    Ok(conflicts(at.delete(file, &first))? && holds(at, file, b"six")?)
}

/// Whether an upload broken off halfway leaves the old file whole.
fn survives_a_cut<H: Http>(
    at: &mut WebDavRemote<H>,
    file: &str,
    rev: String,
) -> Result<bool, SyncError> {
    match overwrite(at, file, &vec![b'n'; CUT], &Expect::Rev(rev), true) {
        Err(SyncError::Offline(_)) => {},
        _ => return Ok(false),
    }
    for _ in 0..3 {
        std::thread::sleep(at.pause.min(Duration::from_secs(1)));
        if !holds(at, file, b"six")? {
            return Ok(false);
        }
    }
    Ok(true)
}

fn holds<H: Http>(at: &mut WebDavRemote<H>, file: &str, bytes: &[u8]) -> Result<bool, SyncError> {
    Ok(done(at.get(file))?.is_some_and(|(there, _)| there == bytes))
}

/// Whether the listing shows the exact name with the same revision as the download.
fn lists<H: Http>(at: &mut WebDavRemote<H>, file: &str, rev: &str) -> Result<bool, SyncError> {
    let name = file.rsplit('/').next().unwrap_or(file);
    let shown = at.client.children(ASIDE)?.unwrap_or_default();
    Ok(shown
        .get(name)
        .is_some_and(|found| found.tag.as_deref() == Some(rev)))
}

/// `None` for a refusal; an error only when the service could not be asked.
fn done<T>(result: Result<T, SyncError>) -> Result<Option<T>, SyncError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(
            err @ (SyncError::Offline(_)
            | SyncError::Auth
            | SyncError::Certificate
            | SyncError::Random(_)
            | SyncError::Full(_)),
        ) => Err(err),
        Err(_) => Ok(None),
    }
}

/// Whether the service refused because the condition did not hold.
fn conflicts<T>(result: Result<T, SyncError>) -> Result<bool, SyncError> {
    match result {
        Err(SyncError::Conflict(_)) => Ok(true),
        other => done(other).map(|_done| false),
    }
}
