//! `If-Match`, `If-None-Match` and `If`, as each server weighs them.

use super::paths::{self, Place};
use super::serve::Call;
use super::{HttpResponse, Server, Style, tree, words};

/// The refusal, if a condition of the request does not hold.
pub(super) fn refusal(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    if server.style == Style::Blind {
        return None;
    }
    if_match(server, call)
        .or_else(|| if_none_match(server, call))
        .or_else(|| if_header(server, call))
}

/// Whether the request has a condition on what it writes.
pub(super) fn any(call: &Call<'_>) -> bool {
    ["if", "if-match", "if-none-match"]
        .iter()
        .any(|name| call.headers.contains_key(*name))
}

fn if_match(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    let wanted = call.headers.get("if-match")?;
    let there = tree::exists(server, &call.path);
    if there && (wanted == "*" || names_tag(server, &call.path, wanted)) {
        return None;
    }
    let mut refused = words::error(server.style, 412, "If-Match");
    let tag = server.tag(&call.path);
    if let Some(tag) = tag.filter(|_| server.style == Style::Nextcloud) {
        refused
            .headers
            .insert("etag".to_owned(), format!("\"{tag}\""));
    }
    Some(refused)
}

fn if_none_match(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    let unwanted = call.headers.get("if-none-match")?;
    let holds = if unwanted == "*" {
        server.style == Style::IgnoresCreate || !tree::exists(server, &call.path)
    } else {
        !names_tag(server, &call.path, unwanted)
    };
    let status = if call.method == "GET" { 304 } else { 412 };
    (!holds).then(|| words::error(server.style, status, "If-None-Match"))
}

/// Whether the list `wanted` holds the file's tag. A weak one never matches.
fn names_tag(server: &Server, path: &str, wanted: &str) -> bool {
    let current = known_tag(server, path);
    let mut each = wanted.split(',').map(str::trim);
    current.is_some_and(|tag| each.any(|one| one == tag))
}

fn known_tag(server: &Server, path: &str) -> Option<String> {
    let tag = server.tag(path)?;
    (server.style != Style::NoTags).then(|| format!("\"{tag}\""))
}

/// Nextcloud ignores an `If` it cannot read, and answers 404 when the file it names is gone.
/// Apache ignores one that names a file the request does not touch, and takes weak tags.
fn if_header(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    let text = call.headers.get("if")?;
    let style = server.style;
    let refused = |status| Some(words::error(style, status, "If"));
    if style == Style::NoIf {
        return refused(412);
    }
    let nextcloud = style == Style::Nextcloud;
    let Some((named, wanted)) = parse(text) else {
        return if nextcloud { None } else { refused(400) };
    };
    let path = named.unwrap_or_else(|| call.path.clone());
    let touched = path == call.path || call.to_path() == Some(&path);
    if !nextcloud && !touched {
        return None;
    }
    if !tree::exists(server, &path) {
        return refused(if nextcloud { 404 } else { 412 });
    }
    let wanted = if nextcloud {
        wanted
    } else {
        wanted.trim_start_matches("W/")
    };
    if known_tag(server, &path).is_some_and(|tag| tag == wanted) {
        None
    } else {
        refused(412)
    }
}

/// Reads `<address> (["tag"])` or `(["tag"])`: the path named, and the tag with its quotes.
fn parse(text: &str) -> Option<(Option<String>, &str)> {
    let (named, list) = match text.strip_prefix('<') {
        Some(rest) => {
            let (address, list) = rest.split_once('>')?;
            let path = match paths::place(address)? {
                Place::Inside(path, _) | Place::Outside(path) => path,
            };
            (Some(path), list)
        },
        None => (None, text),
    };
    let tag = list.trim().strip_prefix("([")?.strip_suffix("])")?;
    let bare = tag.trim_start_matches("W/");
    (bare.len() >= 2 && bare.starts_with('"') && bare.ends_with('"')).then_some((named, tag))
}
