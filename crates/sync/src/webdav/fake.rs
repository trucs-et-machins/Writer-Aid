//! An in-process stand-in for a WebDAV server, for tests.
//!
//! It copies what Nextcloud 35.0.4 and Apache 2.4 `mod_dav` were measured to answer on
//! 2026-12-29, and services that behave worse. It uses only `std` and the names its parent
//! imports, so another crate's tests can include this file with `#[path]`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard};

use super::{Http, HttpRequest, HttpResponse, SyncError};

#[path = "fake/conditions.rs"]
mod conditions;
#[path = "fake/listing.rs"]
mod listing;
#[path = "fake/listing_tests.rs"]
mod listing_tests;
#[path = "fake/methods.rs"]
mod methods;
#[path = "fake/paths.rs"]
mod paths;
#[path = "fake/race_tests.rs"]
mod race_tests;
#[path = "fake/serve.rs"]
mod serve;
#[path = "fake/tests.rs"]
mod tests;
#[path = "fake/tree.rs"]
mod tree;
#[path = "fake/trouble_tests.rs"]
mod trouble_tests;
#[path = "fake/words.rs"]
mod words;

/// The server and the folder on it that the account sees.
pub(crate) const ADDRESS: &str = "https://dav.example/remote.php/webdav";
/// The user name accepted.
pub(crate) const USER: &str = "writer";
/// The app password accepted at first.
pub(crate) const PASSWORD: &str = "synthetic-app-password";

/// Which server the fake behaves like. All but `Nextcloud` answer in Apache's manner, so
/// that only the named fault sets them apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Style {
    /// Strong tags, told after a write; a cut upload destroys the old file.
    Nextcloud,
    /// Weak tags in downloads for a second after a write, none after an upload.
    Apache,
    /// Refuses every `If` header; `If-Match` works. Koofr, as reported.
    NoIf,
    /// Ignores every condition.
    Blind,
    /// Ignores `If-None-Match: *` and `Overwrite: F`; honours tags.
    IgnoresCreate,
    /// Gives no tags at all.
    NoTags,
}

/// What another device does while a write of ours is under way.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    /// Stores a file with these bytes.
    Store(String, Vec<u8>),
    /// Removes a file, or a folder with all it holds.
    Remove(String),
    /// Several changes at once, in order.
    All(Vec<Self>),
}

/// What the fake server holds, and how it misbehaves. Paths are decoded and relative to
/// [`ADDRESS`], such as `Writer Aid/v2/vault.json`.
pub(crate) struct Server {
    style: Style,
    files: BTreeMap<String, tree::Stored>,
    /// Folders; the empty path is the one at [`ADDRESS`].
    pub(crate) folders: BTreeSet<String>,
    writes: u64,
    /// The server's clock in milliseconds; it moves only when a test moves it.
    pub(crate) now: u64,
    /// The password accepted; change it to withdraw [`PASSWORD`].
    pub(crate) password: String,
    /// Requests refused for a wrong password; from ten on, every request gets a 429.
    pub(crate) wrong_tries: u32,
    /// Method and path of each request so far.
    pub(crate) requests: Vec<(String, String)>,
    /// Statuses answered, in order, before anything else is looked at.
    pub(crate) statuses: VecDeque<u16>,
    /// The status one path always gets; 413 and 507 only when it is written.
    pub(crate) refuse: BTreeMap<String, u16>,
    /// The longest upload accepted, and the status a longer one gets.
    pub(crate) limit: Option<(usize, u16)>,
    /// The status of an upload into a missing folder: 409 (Nextcloud) or 403 (Apache) here,
    /// 404 at Nextcloud's other address, `/remote.php/dav/files/NAME`.
    pub(crate) missing_parent: u16,
    /// Files another request holds a lock on: Nextcloud answers 423, but still lists them.
    pub(crate) busy: BTreeSet<String>,
    /// How many more downloads and listings find this file missing though it is there, as in
    /// the instant in which Nextcloud replaces it.
    pub(crate) gap: BTreeMap<String, u32>,
    /// The seconds to wait that a 429 or 503 names.
    pub(crate) retry_after: Option<u64>,
    /// The body of the next listing, sent as it is.
    pub(crate) raw_listing: Option<Vec<u8>>,
    /// A captive portal: the status and HTML every request gets.
    pub(crate) page: Option<(u16, &'static str)>,
    /// Where every request is sent on to, with a 302.
    pub(crate) redirect: Option<String>,
    /// The next write takes effect, but its reply is lost.
    pub(crate) lost_reply: bool,
    /// As `lost_reply`, for the next write with this method, such as `MOVE`.
    pub(crate) lost_on: Option<&'static str>,
    /// Applied after a write's conditions were checked and before it is done, one for each
    /// `MOVE` or upload with a condition: ours lands on top.
    pub(crate) between: VecDeque<Change>,
    /// Applied right after such a write: ours is replaced, though its reply says success.
    pub(crate) after: VecDeque<Change>,
    /// The reply to a write names the tag of what the place holds in the end.
    pub(crate) lying_tag: bool,
}

/// An [`Http`] answering like a WebDAV server; clones share one [`Server`].
///
/// It panics when a request carries no sign-in or goes to another origin.
#[derive(Clone)]
pub(crate) struct Fake(Arc<Mutex<Server>>);

impl fmt::Debug for Fake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Fake").finish_non_exhaustive()
    }
}

impl Fake {
    /// A server of this style with an empty folder at [`ADDRESS`].
    pub(crate) fn new(style: Style) -> Self {
        Self(Arc::new(Mutex::new(Server::new(style))))
    }

    /// The server, to look at or change. Let go of it before the next request.
    pub(crate) fn server(&self) -> MutexGuard<'_, Server> {
        self.0.lock().unwrap()
    }
}

impl Http for Fake {
    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        serve::answer(&mut self.server(), request)
    }

    fn post(
        &mut self,
        _url: &str,
        _headers: &[(&str, &str)],
        _body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        Ok(words::error(self.server().style, 405, "POST"))
    }
}

impl Server {
    fn new(style: Style) -> Self {
        Self {
            style,
            files: BTreeMap::new(),
            folders: BTreeSet::from([String::new()]),
            writes: 0,
            now: 1_800_000_000_000,
            password: PASSWORD.to_owned(),
            wrong_tries: 0,
            requests: Vec::new(),
            statuses: VecDeque::new(),
            refuse: BTreeMap::new(),
            limit: None,
            missing_parent: if style == Style::Nextcloud { 409 } else { 403 },
            busy: BTreeSet::new(),
            gap: BTreeMap::new(),
            retry_after: None,
            raw_listing: None,
            page: None,
            redirect: None,
            lost_reply: false,
            lost_on: None,
            between: VecDeque::new(),
            after: VecDeque::new(),
            lying_tag: false,
        }
    }

    /// Stores a file, as another device would, with the folders above it.
    pub(crate) fn store(&mut self, path: &str, bytes: &[u8]) {
        tree::store(self, path, bytes);
    }

    /// The bytes of a file.
    pub(crate) fn content(&self, path: &str) -> Option<Vec<u8>> {
        self.files.get(path).map(|file| file.bytes.clone())
    }

    /// Removes a file, or a folder with all it holds; the empty path removes everything.
    pub(crate) fn remove(&mut self, path: &str) {
        tree::remove(self, path);
    }

    /// Every file by path.
    pub(crate) fn all(&self) -> BTreeMap<String, Vec<u8>> {
        let copy = |(path, file): (&String, &tree::Stored)| (path.clone(), file.bytes.clone());
        self.files.iter().map(copy).collect()
    }

    /// The tag a listing shows for a file, without quotes.
    pub(crate) fn tag(&self, path: &str) -> Option<String> {
        self.files.get(path).map(|file| file.tag.clone())
    }
}
