//! How the fake server lists folders and answers metadata requests.
//!
//! A listing is read while others write: what changes after its first page comes on a later
//! one, so a path can be listed again with another revision, or as deleted. Every later page
//! also repeats the last entry of the page before.

use std::collections::VecDeque;

use serde_json::{Value, json};

use super::files::{self, file_entry};
use super::{PAGE_SIZE, Server, reply};
use crate::HttpResponse;

/// A listing still being read, by its cursor.
#[derive(Debug)]
pub(crate) struct Paging {
    folder: String,
    recursive: bool,
    left: VecDeque<Value>,
    last: Option<Value>,
}

impl Paging {
    /// Whether the listing shows the lowercase path `path`; a recursive one shows its own
    /// folder too.
    fn shows(&self, path: &str) -> bool {
        if path == self.folder {
            return self.recursive;
        }
        let rest = path.strip_prefix(&self.folder);
        rest.and_then(|rest| rest.strip_prefix('/'))
            .is_some_and(|rest| self.recursive || !rest.contains('/'))
    }
}

/// The first page of the folder that `arg` names.
pub(super) fn list(server: &mut Server, arg: &Value) -> HttpResponse {
    let path = arg["path"].as_str().unwrap();
    let recursive = arg["recursive"].as_bool().unwrap();
    server.lists.push((path.to_owned(), recursive));
    let folder = path.to_lowercase();
    if let Some(refusal) = no_folder(server, &folder) {
        return refusal;
    }
    let mut paging = Paging {
        folder,
        recursive,
        left: VecDeque::new(),
        last: None,
    };
    let folders = server
        .folders
        .iter()
        .filter(|(lower, _)| paging.shows(lower))
        .map(|(lower, display)| folder_entry(lower, display));
    let files = server
        .files
        .iter()
        .filter(|(lower, _)| paging.shows(lower))
        .map(|(lower, file)| file_entry(lower, file));
    paging.left = folders.chain(files).collect();
    page(server, paging)
}

/// The page after the cursor in `arg`. First, what is planned happens: a reset of the
/// cursor, or the next change someone else makes. An unknown cursor is a reset too.
pub(super) fn proceed(server: &mut Server, arg: &Value) -> HttpResponse {
    if let Some(change) = server.meanwhile.pop_front() {
        files::apply(server, &change);
    }
    let paging = server.cursors.remove(arg["cursor"].as_str().unwrap());
    if server.resets > 0 {
        server.resets -= 1;
        return reset();
    }
    let Some(paging) = paging else {
        return reset();
    };
    if let Some(refusal) = no_folder(server, &paging.folder) {
        return refusal;
    }
    page(server, paging)
}

fn reset() -> HttpResponse {
    reply(
        409,
        &json!({"error_summary": "reset/..", "error": {".tag": "reset"}}),
    )
}

/// The refusal to list `folder` if there is none; the App folder is always there.
fn no_folder(server: &Server, folder: &str) -> Option<HttpResponse> {
    let there = folder.is_empty() || server.folders.contains_key(folder);
    let is_file = server.files.contains_key(folder);
    let why = if is_file { "not_folder" } else { "not_found" };
    let summary = format!("path/{why}/..");
    (!there).then(|| reply(409, &json!({"error_summary": summary})))
}

/// Answers the next entries of `paging`, after the last one again, under a new cursor.
fn page(server: &mut Server, mut paging: Paging) -> HttpResponse {
    let mut entries: Vec<Value> = paging.last.take().into_iter().collect();
    let count = PAGE_SIZE.min(paging.left.len());
    entries.extend(paging.left.drain(..count));
    paging.last = entries.last().cloned();
    let has_more = !paging.left.is_empty();
    server.pages += 1;
    let cursor = format!("cursor-{}", server.pages);
    server.cursors.insert(cursor.clone(), paging);
    reply(
        200,
        &json!({"entries": entries, "cursor": cursor, "has_more": has_more}),
    )
}

/// The listed form of a folder.
pub(super) fn folder_entry(lower: &str, display: &str) -> Value {
    json!({".tag": "folder", "path_display": display, "path_lower": lower})
}

/// Adds a change of the lowercase path `path` to every listing being read that shows it.
pub(super) fn note(server: &mut Server, path: &str, entry: &Value) {
    let reading = server.cursors.values_mut();
    for paging in reading.filter(|paging| paging.shows(path)) {
        paging.left.push_back(entry.clone());
    }
}

/// The metadata of a file or folder.
pub(super) fn metadata(server: &mut Server, arg: &Value) -> HttpResponse {
    let path = arg["path"].as_str().unwrap().to_lowercase();
    server.probes.push(path.clone());
    if let Some(summary) = server.refusals.get(&path) {
        return reply(409, &json!({"error_summary": summary}));
    }
    if let Some(file) = server.files.get(&path) {
        return reply(200, &file_entry(&path, file));
    }
    match server.folders.get(&path) {
        Some(display) => reply(200, &folder_entry(&path, display)),
        None => reply(409, &json!({"error_summary": "path/not_found/.."})),
    }
}
