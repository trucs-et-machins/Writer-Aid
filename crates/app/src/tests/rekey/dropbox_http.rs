//! A Dropbox App folder behind the public `wa_sync::Http`, in memory. Listings come in pages
//! of `page` entries, and each later page repeats the last entry of the one before. A folder
//! that lost its files still lists, as empty. Paths and JSON shapes follow the public Dropbox API.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde_json::{Value, json};
use wa_sync::{Http, HttpResponse, SyncError};

/// The token URL the refresh call posts to.
const TOKEN_URL: &str = "https://api.dropboxapi.com/oauth2/token";
const LIST: &str = "https://api.dropboxapi.com/2/files/list_folder";
const LIST_CONTINUE: &str = "https://api.dropboxapi.com/2/files/list_folder/continue";
const METADATA: &str = "https://api.dropboxapi.com/2/files/get_metadata";
const DELETE: &str = "https://api.dropboxapi.com/2/files/delete_v2";
const DOWNLOAD: &str = "https://content.dropboxapi.com/2/files/download";
const UPLOAD: &str = "https://content.dropboxapi.com/2/files/upload";

/// A fake App folder, shared by its clones.
#[derive(Clone)]
pub(super) struct FakeDropbox(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    page: usize,
    /// Files by Dropbox path (`/v3/…`, lowercase): bytes and revision.
    files: BTreeMap<String, (Vec<u8>, String)>,
    /// Every folder that ever held a file.
    folders: BTreeSet<String>,
    /// Listings still being paged: cursor, then the entries and the next index.
    cursors: BTreeMap<String, (Vec<Value>, usize)>,
    revs: u64,
    continued: usize,
}

impl FakeDropbox {
    /// An empty folder whose listings come `page` entries at a time.
    pub(super) fn new(page: usize) -> Self {
        Self(Arc::new(Mutex::new(State {
            page,
            ..State::default()
        })))
    }

    /// Stores a file at a place path, as the place keeps it (`v3/vault.json`).
    pub(super) fn store(&self, path: &str, bytes: &[u8]) {
        self.lock().write(format!("/{path}").to_lowercase(), bytes);
    }

    /// How many listing pages were asked for after the first one.
    pub(super) fn continued(&self) -> usize {
        self.lock().continued
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Http for FakeDropbox {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        let arg = headers
            .iter()
            .find(|(name, _)| *name == "Dropbox-API-Arg")
            .map_or(Value::Null, |(_, value)| json_of(value.as_bytes()));
        let mut state = self.lock();
        Ok(match url {
            TOKEN_URL => reply(200, &json!({"access_token": "synthetic-access-token"})),
            LIST => state.list(&json_of(body)),
            LIST_CONTINUE => state.next(&json_of(body)),
            METADATA => state.metadata(&json_of(body)),
            DELETE => state.delete(&json_of(body)),
            DOWNLOAD => state.download(&arg),
            UPLOAD => state.upload(&arg, body),
            _ => reply(404, &json!({})),
        })
    }
}

impl State {
    /// Writes a file and the folders above it; answers its revision.
    fn write(&mut self, path: String, bytes: &[u8]) -> String {
        self.revs = self.revs.saturating_add(1);
        let rev = format!("rev{}", self.revs);
        let mut folder = path.as_str();
        while let Some((above, _)) = folder.rsplit_once('/') {
            self.folders.insert(above.to_owned());
            folder = above;
        }
        self.files.insert(path, (bytes.to_vec(), rev.clone()));
        rev
    }

    fn list(&mut self, body: &Value) -> HttpResponse {
        let path = body["path"].as_str().unwrap_or_default().to_lowercase();
        let recursive = body["recursive"].as_bool().unwrap_or(false);
        let Some(entries) = self.entries(&path, recursive) else {
            return not_found();
        };
        let cursor = format!("cursor{}", self.cursors.len());
        self.cursors.insert(cursor.clone(), (entries, 0));
        self.page_of(&cursor)
    }

    fn next(&mut self, body: &Value) -> HttpResponse {
        let cursor = body["cursor"].as_str().unwrap_or_default().to_owned();
        self.continued = self.continued.saturating_add(1);
        self.page_of(&cursor)
    }

    /// The next page of the listing `cursor`, moving its position past the page.
    fn page_of(&mut self, cursor: &str) -> HttpResponse {
        let page = self.page.max(1);
        let Some((entries, at)) = self.cursors.get_mut(cursor) else {
            return refused("reset/");
        };
        let end = at.saturating_add(page).min(entries.len());
        let shown: Vec<Value> = entries[at.saturating_sub(1)..end].to_vec();
        *at = end;
        let has_more = end < entries.len();
        reply(
            200,
            &json!({"entries": shown, "cursor": cursor, "has_more": has_more}),
        )
    }

    /// The entries under `path` (`""`: the App folder); `None` when the folder is missing.
    fn entries(&self, path: &str, recursive: bool) -> Option<Vec<Value>> {
        let prefix = if path.is_empty() {
            "/".to_owned()
        } else {
            format!("{path}/")
        };
        let members = self.files.keys().filter(|key| key.starts_with(&prefix));
        if !path.is_empty() && !self.folders.contains(path) {
            return None;
        }
        let mut folders = BTreeSet::new();
        let mut out = Vec::new();
        for key in members {
            let Some(rest) = key.strip_prefix(&prefix) else {
                continue;
            };
            match rest.split_once('/') {
                Some((first, _)) if !recursive => {
                    folders.insert(first.to_owned());
                },
                _ => out.push(file_json(key, &self.files[key])),
            }
        }
        for first in folders {
            out.push(json!({".tag": "folder", "path_lower": format!("{prefix}{first}")}));
        }
        Some(out)
    }

    fn metadata(&self, body: &Value) -> HttpResponse {
        let path = body["path"].as_str().unwrap_or_default().to_lowercase();
        if let Some(file) = self.files.get(&path) {
            return reply(200, &file_json(&path, file));
        }
        let folder = format!("{path}/");
        if self.files.keys().any(|key| key.starts_with(&folder)) {
            return reply(200, &json!({".tag": "folder", "path_lower": path}));
        }
        not_found()
    }

    fn download(&self, arg: &Value) -> HttpResponse {
        let path = arg["path"].as_str().unwrap_or_default().to_lowercase();
        let Some((bytes, rev)) = self.files.get(&path) else {
            return not_found();
        };
        let mut response = reply(200, &json!({}));
        response.body.clone_from(bytes);
        let meta = json!({"rev": rev}).to_string();
        response
            .headers
            .insert("dropbox-api-result".to_owned(), meta);
        response
    }

    fn upload(&mut self, arg: &Value, bytes: &[u8]) -> HttpResponse {
        let path = arg["path"].as_str().unwrap_or_default().to_lowercase();
        let mode = arg["mode"][".tag"].as_str().unwrap_or_default();
        let current = self.files.get(&path).map(|file| file.1.clone());
        let allowed = match (mode, current) {
            ("add", None) => true,
            ("update", Some(rev)) => arg["mode"]["update"].as_str() == Some(rev.as_str()),
            _ => false,
        };
        if !allowed {
            return conflict();
        }
        let rev = self.write(path, bytes);
        reply(200, &json!({"rev": rev}))
    }

    fn delete(&mut self, body: &Value) -> HttpResponse {
        let path = body["path"].as_str().unwrap_or_default().to_lowercase();
        match self.files.get(&path) {
            None => not_found(),
            Some((_, rev)) if body["parent_rev"].as_str() != Some(rev.as_str()) => conflict(),
            Some(_) => {
                self.files.remove(&path);
                reply(200, &json!({}))
            },
        }
    }
}

/// The Dropbox JSON of a file at `path`.
fn file_json(path: &str, file: &(Vec<u8>, String)) -> Value {
    json!({
        ".tag": "file",
        "path_lower": path,
        "rev": file.1,
        "size": file.0.len(),
    })
}

fn json_of(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

fn reply(status: u16, body: &Value) -> HttpResponse {
    HttpResponse {
        status,
        headers: BTreeMap::new(),
        body: body.to_string().into_bytes(),
    }
}

fn refused(why: &str) -> HttpResponse {
    reply(409, &json!({"error_summary": why}))
}

fn not_found() -> HttpResponse {
    refused("path/not_found/")
}

fn conflict() -> HttpResponse {
    refused("path/conflict/file/")
}
