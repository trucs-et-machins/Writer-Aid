//! WebDAV remote: Nextcloud, Koofr and other services that pass the connect test (ADR 0041).
//!
//! Servers compare a file's tag first and write later, so two writers can both be told
//! "saved", and a cut upload can destroy the file it replaces. Therefore a file is uploaded
//! aside, moved in under a condition, and read back: only the read-back says what is there.

mod account;
mod check;
mod client;
mod list;
pub mod nextcloud;
mod place;
mod reply;
mod write;
mod xml;

#[cfg(test)]
mod fake;
#[cfg(test)]
mod real_tests;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::time::Duration;

pub use account::Account;
pub use check::check;
pub use place::Address;
pub use write::Writing;

use client::{Carry, Client};

use crate::dropbox::secret::Secret;
use crate::error::{RemoteError, SyncError};
use crate::http::Http;
#[cfg(test)]
use crate::http::{HttpRequest, HttpResponse};
use crate::layout;
use crate::remote::{Expect, Remote, RemoteEntry};

/// How long to wait before asking again for a header that seems to be gone.
const PAUSE: Duration = Duration::from_secs(1);

/// A [`Remote`] in the folder "Writer Aid" of one account.
///
/// After a refused sign-in it sends nothing more: servers block an address that keeps
/// trying. Make a new one once the writer asked for it.
pub struct WebDavRemote<H> {
    client: Client<H>,
    writing: Writing,
    /// Starts the name of every file this device uploads aside.
    device: String,
    /// Folders known to be there.
    folders: BTreeSet<String>,
    /// Vault folders whose header was listed before.
    headers: BTreeSet<String>,
    /// Whether what an earlier session left aside was removed.
    swept: bool,
    pause: Duration,
}

impl<H: Http> WebDavRemote<H> {
    /// The place `account` names, written to as [`check`] found out. `device` is any short
    /// name of this device in letters and digits.
    pub fn new(http: H, account: Account, writing: Writing, device: &str) -> Self {
        let device = device.chars().filter(char::is_ascii_alphanumeric).collect();
        Self {
            client: Client::new(http, account),
            writing,
            device,
            folders: BTreeSet::new(),
            headers: BTreeSet::new(),
            swept: false,
            pause: PAUSE,
        }
    }
}

impl<H> fmt::Debug for WebDavRemote<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WebDavRemote")
            .field("writing", &self.writing)
            .finish_non_exhaustive()
    }
}

/// Whether `path` is the header of a vault, whose absence would stop every device.
fn is_header(path: &str) -> bool {
    path.rsplit('/').next() == Some(layout::HEADER)
}

impl<H: Http> Remote for WebDavRemote<H> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let entries = list::listing(self)?;
        list::sweep(self);
        Ok(entries)
    }

    /// A header not found is asked for again: a server that moves a file in takes the old one
    /// away first.
    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        match self.client.download(path) {
            Err(SyncError::NotFound(_)) if is_header(path) => {
                std::thread::sleep(self.pause);
                self.client.download(path)
            },
            found => found,
        }
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        write::make_parents(self, path)?;
        match self.writing {
            Writing::Aside => write::move_in(self, path, bytes, expect)?,
            Writing::Direct => write::overwrite(self, path, bytes, expect, false)?,
        }
        write::read_back(self, path, bytes)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let tag = write::quoted(rev);
        let carry = Carry {
            headers: &[("If-Match", &tag)],
            ..Carry::default()
        };
        let reply = self.client.send("DELETE", path, &carry)?;
        match reply::check(reply, path) {
            Err(SyncError::Conflict(_)) if self.client.is_missing(path)? => {
                Err(SyncError::not_found(path))
            },
            checked => checked.map(|_reply| ()),
        }
    }
}
