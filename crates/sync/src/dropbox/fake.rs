//! An in-process stand-in for the Dropbox API, for contract tests.
//!
//! It follows Dropbox's published API specification (`files.stone` and `auth.stone` in
//! `dropbox/dropbox-api-spec`). What that leaves open is listed in `docs/architecture/dropbox.md`.

use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::rc::Rc;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

mod files;
mod listing;

pub(crate) use files::{Change, Stored};

use super::api::{DELETE, DOWNLOAD, LIST, LIST_CONTINUE, METADATA, TOKEN, UPLOAD};
use crate::encode::base64url;
use crate::{Http, HttpResponse, SyncError};

/// The app key every test client uses.
pub(crate) const APP_KEY: &str = "test-app-key";
/// The code Dropbox "shows" to the user.
pub(crate) const CODE: &str = "pasted-code";
/// Entries per listing page, small enough to force follow-up requests.
const PAGE_SIZE: usize = 2;

/// What the fake server holds, and how it misbehaves.
#[derive(Debug, Default)]
pub(crate) struct Server {
    /// Files by lowercase Dropbox path.
    pub(crate) files: BTreeMap<String, Stored>,
    /// Folders by lowercase path, with the name they were created with. They stay when their
    /// last file goes.
    folders: BTreeMap<String, String>,
    /// Access tokens accepted; clear it to expire them all.
    pub(crate) access: BTreeSet<String>,
    /// The only refresh token accepted.
    pub(crate) refresh: String,
    /// The PKCE challenge of the pending sign-in.
    pub(crate) challenge: String,
    /// Statuses returned, in order, before anything else is looked at.
    pub(crate) statuses: VecDeque<u16>,
    /// Refuse every access token, even fresh ones.
    pub(crate) refuse_access: bool,
    /// Tokens granted so far.
    pub(crate) grants: u32,
    /// URLs requested so far, with their lowercase headers.
    pub(crate) requests: Vec<(String, BTreeMap<String, String>)>,
    /// Folders listed so far, and whether recursively.
    pub(crate) lists: Vec<(String, bool)>,
    /// Paths whose metadata was asked for so far.
    pub(crate) probes: Vec<String>,
    /// Error summaries answered (409) for the metadata of these lowercase paths.
    pub(crate) refusals: BTreeMap<String, String>,
    /// What others do while a listing is read: one change before each page after the first.
    pub(crate) meanwhile: VecDeque<Change>,
    /// How many more follow-up requests answer that the cursor is no longer valid.
    pub(crate) resets: u32,
    /// The seconds to wait that a 429 or 503 names.
    pub(crate) retry_after: Option<u64>,
    /// Listings being read, by cursor.
    cursors: BTreeMap<String, listing::Paging>,
    pages: u64,
    writes: u64,
}

/// An [`Http`] answering like Dropbox; clones share one [`Server`].
#[derive(Debug, Clone)]
pub(crate) struct Fake(Rc<RefCell<Server>>);

impl Fake {
    pub(crate) fn new() -> Self {
        let server = Server {
            refresh: "refresh-0".to_owned(),
            ..Server::default()
        };
        Self(Rc::new(RefCell::new(server)))
    }

    pub(crate) fn server(&self) -> RefMut<'_, Server> {
        self.0.borrow_mut()
    }
}

impl Http for Fake {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        let lowercase = headers
            .iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), (*value).to_owned()));
        Ok(self.server().answer(url, &lowercase.collect(), body))
    }
}

impl Server {
    /// Stores a file at `rev`, replacing the one whose path differs only in case, and
    /// creates the folders above it.
    pub(crate) fn store(&mut self, path: &str, bytes: &[u8], rev: &str) {
        files::store(self, path, bytes, rev);
    }

    /// Empties the App folder.
    pub(crate) fn wipe(&mut self) {
        self.files.clear();
        self.folders.clear();
    }

    fn answer(
        &mut self,
        url: &str,
        headers: &BTreeMap<String, String>,
        body: &[u8],
    ) -> HttpResponse {
        assert!(
            headers.values().all(|value| value.is_ascii()),
            "headers are ASCII"
        );
        self.requests.push((url.to_owned(), headers.clone()));
        if let Some(status) = self.statuses.pop_front() {
            return self.refusal(status);
        }
        if url == TOKEN {
            return self.token(body);
        }
        let token = headers["authorization"].strip_prefix("Bearer ").unwrap();
        if self.refuse_access || !self.access.contains(token) {
            return reply(401, &json!({"error_summary": "expired_access_token/"}));
        }
        let content_type = headers.get("content-type").map(String::as_str);
        match url {
            LIST | LIST_CONTINUE | DELETE | METADATA => {
                assert_eq!(content_type, Some("application/json"), "JSON endpoint");
                let arg: Value = serde_json::from_slice(body).unwrap();
                match url {
                    DELETE => files::delete(self, &arg),
                    METADATA => listing::metadata(self, &arg),
                    LIST => listing::list(self, &arg),
                    _ => listing::proceed(self, &arg),
                }
            },
            DOWNLOAD => {
                assert_eq!(content_type, None, "downloads send no body");
                files::download(
                    self,
                    &serde_json::from_str(&headers["dropbox-api-arg"]).unwrap(),
                )
            },
            UPLOAD => {
                assert_eq!(content_type, Some("application/octet-stream"), "raw upload");
                files::upload(
                    self,
                    &serde_json::from_str(&headers["dropbox-api-arg"]).unwrap(),
                    body,
                )
            },
            other => panic!("unexpected endpoint {other}"),
        }
    }

    /// A planned refusal; a 429 or 503 says how long to wait, in its header and a 429 also in
    /// its body.
    fn refusal(&self, status: u16) -> HttpResponse {
        let mut body = json!({"error_summary": "too_many_requests/.."});
        let wait = self.retry_after.filter(|_| matches!(status, 429 | 503));
        if let Some(seconds) = wait {
            let reason = json!({".tag": "too_many_requests"});
            body["error"] = json!({"reason": reason, "retry_after": seconds});
        }
        let mut response = reply(status, &body);
        if let Some(seconds) = wait {
            let header = ("retry-after".to_owned(), seconds.to_string());
            response.headers.extend([header]);
        }
        response
    }

    fn token(&mut self, body: &[u8]) -> HttpResponse {
        let text = std::str::from_utf8(body).unwrap();
        let form: BTreeMap<&str, &str> = text
            .split('&')
            .map(|pair| pair.split_once('=').unwrap())
            .collect();
        assert_eq!(form["client_id"], APP_KEY, "client id");
        let granted = match form["grant_type"] {
            "refresh_token" => form["refresh_token"] == self.refresh,
            "authorization_code" => {
                let challenge = base64url(&Sha256::digest(form["code_verifier"].as_bytes()));
                form["code"] == CODE && challenge == self.challenge
            },
            other => panic!("unexpected grant {other}"),
        };
        if !granted {
            return reply(
                400,
                &json!({"error": "invalid_grant", "error_description": "detail"}),
            );
        }
        self.grants += 1;
        let access = format!("access-{}", self.grants);
        self.access.insert(access.clone());
        let tokens = json!({"access_token": access, "token_type": "bearer",
            "expires_in": 14_400, "refresh_token": self.refresh, "account_id": "dbid:test"});
        reply(200, &tokens)
    }
}

pub(crate) fn reply(status: u16, body: &Value) -> HttpResponse {
    HttpResponse {
        status,
        headers: BTreeMap::new(),
        body: body.to_string().into_bytes(),
    }
}
