//! What the fake App folder holds: files and folders, told apart without regard to case.

use std::collections::BTreeMap;

use serde_json::{Value, json};

use super::{Server, listing, reply};
use crate::HttpResponse;
use crate::encode::header_json;

/// One file: the name it was created with, its content and its revision.
#[derive(Debug)]
pub(crate) struct Stored {
    pub(crate) display: String,
    pub(crate) bytes: Vec<u8>,
    pub(crate) rev: String,
}

/// What another device or the web page does while a listing is read.
#[derive(Debug)]
pub(crate) enum Change {
    /// A file is written.
    Write(&'static str, &'static [u8]),
    /// A file, or a folder with all it holds, is deleted.
    Delete(&'static str),
}

/// The listed form of the file at the lowercase path `lower`.
pub(super) fn file_entry(lower: &str, file: &Stored) -> Value {
    json!({".tag": "file", "path_display": file.display, "path_lower": lower,
        "rev": file.rev, "size": file.bytes.len(), "content_hash": "unused"})
}

/// Stores a file at `rev`, replacing the one whose path differs only in case, and
/// creates the folders above it.
pub(super) fn store(server: &mut Server, path: &str, bytes: &[u8], rev: &str) {
    let lower = path.to_lowercase();
    for folder in above(path) {
        let known = folder.to_lowercase();
        if !server.folders.contains_key(&known) {
            let entry = listing::folder_entry(&known, &folder);
            server.folders.insert(known.clone(), folder);
            listing::note(server, &known, &entry);
        }
    }
    let known = server.files.remove(&lower).map(|file| file.display);
    let file = Stored {
        display: known.unwrap_or_else(|| path.to_owned()),
        bytes: bytes.to_vec(),
        rev: rev.to_owned(),
    };
    let entry = file_entry(&lower, &file);
    server.files.insert(lower.clone(), file);
    listing::note(server, &lower, &entry);
}

/// Deletes a file, or a folder with all it holds; the folders above stay.
fn remove(server: &mut Server, path: &str) {
    let lower = path.to_lowercase();
    let inside = format!("{lower}/");
    let kept = |other: &String| *other != lower && !other.starts_with(&inside);
    server.files.retain(|other, _| kept(other));
    server.folders.retain(|other, _| kept(other));
    let entry = json!({".tag": "deleted", "path_display": path, "path_lower": lower});
    listing::note(server, &lower, &entry);
}

pub(super) fn apply(server: &mut Server, change: &Change) {
    match change {
        Change::Write(path, bytes) => {
            let rev = next_rev(server);
            store(server, path, bytes, &rev);
        },
        Change::Delete(path) => remove(server, path),
    }
}

fn next_rev(server: &mut Server) -> String {
    server.writes += 1;
    format!("{:012x}", 0x5A00 + server.writes)
}

pub(super) fn download(server: &Server, arg: &Value) -> HttpResponse {
    let path = arg["path"].as_str().unwrap().to_lowercase();
    let Some(file) = server.files.get(&path) else {
        let missing = !server.folders.contains_key(&path);
        let why = if missing { "not_found" } else { "not_file" };
        let summary = format!("path/{why}/..");
        return reply(
            409,
            &json!({"error_summary": summary, "error": {".tag": "path"}}),
        );
    };
    let meta = file_entry(&path, file).to_string();
    HttpResponse {
        status: 200,
        headers: BTreeMap::from([("dropbox-api-result".to_owned(), header_json(&meta))]),
        body: file.bytes.clone(),
    }
}

pub(super) fn upload(server: &mut Server, arg: &Value, body: &[u8]) -> HttpResponse {
    assert_eq!(arg["autorename"], false, "never autorename");
    assert_eq!(arg["mute"], true, "no notifications");
    assert_eq!(arg["strict_conflict"], true, "strict conflicts");
    let path = arg["path"].as_str().unwrap();
    let lower = path.to_lowercase();
    if server.folders.contains_key(&lower) {
        return reply(409, &json!({"error_summary": "path/conflict/folder/.."}));
    }
    let current = server.files.get(&lower).map(|file| file.rev.as_str());
    let allowed = match arg["mode"][".tag"].as_str().unwrap() {
        "add" => current.is_none(),
        "update" => current.is_some() && current == arg["mode"]["update"].as_str(),
        other => panic!("unexpected mode {other}"),
    };
    if !allowed {
        return reply(409, &json!({"error_summary": "path/conflict/file/.."}));
    }
    let rev = next_rev(server);
    store(server, path, body, &rev);
    reply(200, &file_entry(&lower, &server.files[&lower]))
}

pub(super) fn delete(server: &mut Server, arg: &Value) -> HttpResponse {
    let path = arg["path"].as_str().unwrap().to_lowercase();
    let Some(file) = server.files.get(&path) else {
        return reply(409, &json!({"error_summary": "path_lookup/not_found/.."}));
    };
    if arg["parent_rev"].as_str() != Some(file.rev.as_str()) {
        return reply(
            409,
            &json!({"error_summary": "path_write/conflict/file/.."}),
        );
    }
    let metadata = file_entry(&path, file);
    remove(server, &path);
    reply(200, &json!({"metadata": metadata}))
}

/// The folders above `path`, outermost first.
fn above(path: &str) -> Vec<String> {
    let mut parts: Vec<&str> = path.split('/').collect();
    parts.pop();
    let ends = 2..=parts.len();
    ends.map(|end| parts[..end].join("/")).collect()
}
