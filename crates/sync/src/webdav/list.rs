//! Listing the place, folder by folder. A folder counts only if the server lists it whole and
//! names the folder itself; anything else stops the round before it changes something.

use super::WebDavRemote;
use super::client::Children;
use super::write::{ASIDE, discard};
use crate::error::SyncError;
use crate::http::Http;
use crate::layout::{self, HEADER};
use crate::remote::RemoteEntry;
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR, other_folder};

/// Every file of this app's formats, and the headers of others, looked for but not read.
pub(super) fn listing<H: Http>(at: &mut WebDavRemote<H>) -> Result<Vec<RemoteEntry>, SyncError> {
    let root = at.client.children("")?.ok_or(SyncError::Vanished)?;
    let mut out = Vec::new();
    if root.get(HEADER).is_some_and(|found| !found.folder) {
        out.push(RemoteEntry::unreadable(HEADER.to_owned()));
    }
    for name in root
        .iter()
        .filter(|(_, found)| found.folder)
        .map(|(name, _)| name)
    {
        if name == FORMAT_DIR {
            let _header = vault(at, FORMAT_DIR, &mut out)?;
        } else if name == FORMAT3_DIR {
            for generation in vault(at, FORMAT3_DIR, &mut out)? {
                let _more = vault(at, &format!("{FORMAT3_DIR}/{generation}"), &mut out)?;
            }
        } else if other_folder(name) {
            let inside = at.client.children(name)?.unwrap_or_default();
            if inside.get(HEADER).is_some_and(|found| !found.folder) {
                out.push(RemoteEntry::unreadable(format!("{name}/{HEADER}")));
            }
        }
    }
    Ok(out)
}

/// Lists the vault folder `dir`: its files and those of its layout folders. Answers the
/// folders in it that may be a key generation's. A header that was there before and seems
/// gone is looked for twice: a server that moves a file in takes the old one away first.
fn vault<H: Http>(
    at: &mut WebDavRemote<H>,
    dir: &str,
    out: &mut Vec<RemoteEntry>,
) -> Result<Vec<String>, SyncError> {
    let mut inside = at.client.children(dir)?.unwrap_or_default();
    if !inside.contains_key(HEADER) && at.headers.contains(dir) {
        std::thread::sleep(at.pause);
        inside = at.client.children(dir)?.unwrap_or_default();
    }
    if inside.contains_key(HEADER) {
        at.headers.insert(dir.to_owned());
    }
    take(dir, &inside, out);
    for folder in layout::DIRS {
        if inside.get(folder).is_some_and(|found| found.folder) {
            let path = format!("{dir}/{folder}");
            let files = at.client.children(&path)?.unwrap_or_default();
            take(&path, &files, out);
        }
    }
    let folders = inside.into_iter().filter(|(_, found)| found.folder);
    let names = folders.map(|(name, _)| name);
    Ok(names.filter(|name| layout::is_generation(name)).collect())
}

/// Once a session, removes what earlier ones of this device left aside after a cut. What
/// cannot be removed only takes room.
pub(super) fn sweep<H: Http>(at: &mut WebDavRemote<H>) {
    if core::mem::replace(&mut at.swept, true) {
        return;
    }
    let ours = format!("{}-", at.device);
    let left = at.client.children(ASIDE).ok().flatten().unwrap_or_default();
    for name in left.keys().filter(|name| name.starts_with(&ours)) {
        discard(at, &format!("{ASIDE}/{name}"));
    }
}

/// Adds the files among `children` of the folder `dir`; one without a tag is unreadable.
fn take(dir: &str, children: &Children, out: &mut Vec<RemoteEntry>) {
    for (name, found) in children.iter().filter(|(_, found)| !found.folder) {
        let path = format!("{dir}/{name}");
        out.push(match &found.tag {
            Some(tag) if !found.refused => RemoteEntry {
                path,
                rev: tag.clone(),
                size: found.size.unwrap_or(0),
                unreadable: false,
            },
            _ => RemoteEntry::unreadable(path),
        });
    }
}
