//! Writing a file so that neither a cut upload nor a second writer can lose a version unseen.

use super::{Carry, WebDavRemote, place, reply};
use crate::error::SyncError;
use crate::http::Http;
use crate::remote::Expect;

/// The folder of the place where uploads wait until they are moved in.
pub(super) const ASIDE: &str = "tmp";

/// How files reach their place, found out by the connect test.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Writing {
    /// Uploaded aside, then moved in under a condition: a cut upload touches no file.
    Aside,
    /// Uploaded straight to their place, where a cut upload was seen to leave the old file.
    Direct,
}

/// The revision `rev` as an HTTP tag.
pub(super) fn quoted(rev: &str) -> String {
    format!("\"{rev}\"")
}

/// Downloads `path`. A header not found is asked for again: a server that moves a file in
/// takes the old one away first.
pub(super) fn fetch<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
) -> Result<(Vec<u8>, String), SyncError> {
    match at.client.download(path) {
        Err(SyncError::NotFound(_)) if super::is_header(path) => {
            std::thread::sleep(at.pause);
            at.client.download(path)
        },
        found => found,
    }
}

/// Writes `path` if `expect` holds there, and answers the revision it reads back.
pub(super) fn put<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
    bytes: &[u8],
    expect: &Expect,
) -> Result<String, SyncError> {
    make_parents(at, path)?;
    match at.writing {
        Writing::Aside => move_in(at, path, bytes, expect)?,
        Writing::Direct => overwrite(at, path, bytes, expect, false)?,
    }
    read_back(at, path, bytes)
}

/// Tells trouble with one file from trouble with the server: if the place itself still
/// answers, only `path` waits and the others go on.
pub(super) fn of_one_file<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
    err: SyncError,
) -> SyncError {
    let (SyncError::Offline(reason) | SyncError::Protocol(reason)) = &err else {
        return err;
    };
    if at.client.answers() {
        return SyncError::unreadable(path, reason);
    }
    err
}

/// Uploads `bytes` aside, then moves them to `path` if `expect` holds there.
pub(super) fn move_in<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
    bytes: &[u8],
    expect: &Expect,
) -> Result<(), SyncError> {
    make_folder(at, ASIDE)?;
    let aside = format!("{ASIDE}/{}-{}", at.device, random_name()?);
    let carry = Carry {
        body: bytes,
        ..Carry::default()
    };
    let sent = at.client.send("PUT", &aside, &carry)?;
    reply::check(sent, path).map_err(|err| missed(at, path, err))?;
    let moved = rename(at, &aside, path, expect);
    if moved.is_err() {
        discard(at, &aside);
    }
    moved.map_err(|err| missed(at, path, err))
}

fn rename<H: Http>(
    at: &mut WebDavRemote<H>,
    from: &str,
    path: &str,
    expect: &Expect,
) -> Result<(), SyncError> {
    let to = at.client.account().address().url(&place::ours(path));
    let condition;
    let headers: &[(&str, &str)] = match expect {
        Expect::Absent => &[("Destination", &to), ("Overwrite", "F")],
        Expect::Rev(rev) => {
            condition = format!("<{to}> ([{}])", quoted(rev));
            &[("Destination", &to), ("Overwrite", "T"), ("If", &condition)]
        },
    };
    let carry = Carry {
        headers,
        ..Carry::default()
    };
    let reply = at.client.send("MOVE", from, &carry)?;
    match reply::check(reply, path) {
        Err(SyncError::NotFound(_)) => Err(SyncError::conflict(path)),
        checked => checked.map(|_reply| ()),
    }
}

/// Uploads `bytes` straight to `path` if `expect` holds there; with `cut`, breaks off.
pub(super) fn overwrite<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
    bytes: &[u8],
    expect: &Expect,
    cut: bool,
) -> Result<(), SyncError> {
    let tag;
    let headers = match expect {
        Expect::Absent => [("If-None-Match", "*")],
        Expect::Rev(rev) => {
            tag = quoted(rev);
            [("If-Match", tag.as_str())]
        },
    };
    let carry = Carry {
        headers: &headers,
        body: bytes,
        cut,
        ..Carry::default()
    };
    let reply = at.client.send("PUT", path, &carry)?;
    match reply::check(reply, path) {
        Err(err) => Err(missed(at, path, err)),
        Ok(_) => Ok(()),
    }
}

/// The revision of `path`, only if it holds `bytes` now. What the write itself answered is
/// not used: it can be the revision of another writer's version.
pub(super) fn read_back<H: Http>(
    at: &mut WebDavRemote<H>,
    path: &str,
    bytes: &[u8],
) -> Result<String, SyncError> {
    match at.client.download(path) {
        Ok((there, rev)) if there == bytes => Ok(rev),
        Ok(_) | Err(SyncError::NotFound(_)) => Err(SyncError::conflict(path)),
        Err(err) => Err(err),
    }
}

/// Creates the folders above `path` that are not known to exist.
pub(super) fn make_parents<H: Http>(at: &mut WebDavRemote<H>, path: &str) -> Result<(), SyncError> {
    let ends: Vec<usize> = path.match_indices('/').map(|(end, _)| end).collect();
    for end in ends {
        make_folder(at, path.get(..end).unwrap_or_default())
            .map_err(|err| missed(at, path, err))?;
    }
    Ok(())
}

/// Creates the folder `path`, unless it is known to exist; `""` is the place itat.
pub(super) fn make_folder<H: Http>(at: &mut WebDavRemote<H>, path: &str) -> Result<(), SyncError> {
    if at.folders.contains(path) {
        return Ok(());
    }
    let made = at
        .client
        .send("MKCOL", &format!("{path}/"), &Carry::default())?;
    match reply::check(made, path) {
        Err(SyncError::Conflict(_) | SyncError::Protocol(_))
            if at.client.children(path)?.is_some() => {},
        checked => checked.map(|_reply| ())?,
    }
    at.folders.insert(path.to_owned());
    Ok(())
}

/// After a write failed: the folders are looked for again next time, as one may be gone (Apache
/// then answers 403 or 500). Something missing on the way to `path` is a conflict.
fn missed<H>(at: &mut WebDavRemote<H>, path: &str, err: SyncError) -> SyncError {
    at.folders.clear();
    if matches!(err, SyncError::NotFound(_)) {
        return SyncError::conflict(path);
    }
    err
}

/// Removes a file of ours that waits aside; one that stays is removed by a later session.
pub(super) fn discard<H: Http>(at: &mut WebDavRemote<H>, aside: &str) {
    match at.client.send("DELETE", aside, &Carry::default()) {
        Ok(_) | Err(_) => {},
    }
}

/// A name nobody else uses.
pub(super) fn random_name() -> Result<String, SyncError> {
    let mut bytes = [0_u8; 16];
    getrandom::fill(&mut bytes).map_err(SyncError::Random)?;
    Ok(crate::encode::content_hash(&bytes)
        .chars()
        .take(26)
        .collect())
}
