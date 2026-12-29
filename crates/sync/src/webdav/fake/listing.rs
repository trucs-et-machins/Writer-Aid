//! `PROPFIND`, in the XML of the two servers.

use super::serve::Call;
use super::{HttpResponse, Server, Style, paths, tree, words};

/// Whether this look at `path` falls into the instant in which it is replaced.
pub(super) fn in_gap(server: &mut Server, path: &str) -> bool {
    let Some(left) = server.gap.get_mut(path).filter(|left| **left > 0) else {
        return false;
    };
    *left -= 1;
    true
}

/// Lists a file or folder.
pub(super) fn propfind(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    let style = server.style;
    let nextcloud = style == Style::Nextcloud;
    if let Some(body) = server.raw_listing.take() {
        return multistatus(style, &body);
    }
    let depth = call.headers.get("depth").map(String::as_str);
    let levels = match depth {
        Some("0") => 0,
        Some("1") => 1,
        None if nextcloud => 1,
        Some("infinity") if nextcloud => usize::MAX,
        Some("infinity") | None => return words::error(style, 403, "Depth"),
        Some(_) => return words::error(style, 400, "Depth"),
    };
    let Some(wanted) = wanted(call.body) else {
        return words::error(style, 400, "the request is not XML");
    };
    let mut shown = below(server, &call.path, levels);
    shown.retain(|path| !in_gap(server, path));
    if shown.first() != Some(&call.path) {
        return words::error(style, 404, &call.path);
    }
    let entries: String = shown
        .iter()
        .map(|path| entry(server, path, &wanted))
        .collect();
    let body = if nextcloud {
        format!(
            "<?xml version=\"1.0\"?>\n<d:multistatus xmlns:d=\"DAV:\" \
             xmlns:s=\"http://sabredav.org/ns\" xmlns:oc=\"http://owncloud.org/ns\" \
             xmlns:nc=\"http://nextcloud.org/ns\">{entries}</d:multistatus>\n"
        )
    } else {
        format!(
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n\
             <D:multistatus xmlns:D=\"DAV:\" xmlns:ns0=\"DAV:\">\n{entries}</D:multistatus>\n"
        )
    };
    multistatus(style, body.as_bytes())
}

fn multistatus(style: Style, body: &[u8]) -> HttpResponse {
    let kind = if style == Style::Nextcloud {
        "application/xml; charset=utf-8"
    } else {
        "text/xml; charset=\"utf-8\""
    };
    words::reply(207, &[("content-type", kind)], body)
}

/// `top` if it exists, then what is up to `levels` below it. Apache does not sort, so its
/// order is turned round here.
fn below(server: &Server, top: &str, levels: usize) -> Vec<String> {
    let inside = |path: &String| {
        let rest = if top.is_empty() {
            Some(path.as_str())
        } else {
            path.strip_prefix(top)
                .and_then(|rest| rest.strip_prefix('/'))
        };
        rest.is_some_and(|rest| !rest.is_empty() && rest.split('/').count() <= levels)
    };
    let all = server.files.keys().chain(&server.folders);
    let mut paths: Vec<String> = all.filter(|path| inside(path)).cloned().collect();
    paths.sort();
    if server.style != Style::Nextcloud {
        paths.reverse();
    }
    if tree::exists(server, top) {
        paths.insert(0, top.to_owned());
    }
    paths
}

/// The local names of the properties asked for, none meaning all; `None` when the body is
/// not XML.
fn wanted(body: &[u8]) -> Option<Vec<String>> {
    let text = std::str::from_utf8(body).ok()?.trim();
    if text.is_empty() {
        return Some(Vec::new());
    }
    let mut names = Vec::new();
    let mut inside = false;
    let mut last = "";
    for piece in text.split('<').skip(1) {
        let (tag, _) = piece.split_once('>')?;
        let closing = tag.starts_with('/');
        let bare = tag.trim_matches('/').split_whitespace().next()?;
        let name = bare.rsplit(':').next()?;
        if name == "prop" {
            inside = !closing;
        } else if inside && !closing {
            names.push(name.to_owned());
        }
        last = if closing { name } else { "" };
    }
    (last == "propfind").then_some(names)
}

/// What each server tells unasked.
const ALL: [&str; 5] = [
    "getlastmodified",
    "getcontentlength",
    "resourcetype",
    "getetag",
    "getcontenttype",
];

/// One file or folder: the properties it has, then those it lacks if they were asked for.
fn entry(server: &Server, path: &str, wanted: &[String]) -> String {
    let nextcloud = server.style == Style::Nextcloud;
    let names: Vec<&str> = if wanted.is_empty() {
        ALL.to_vec()
    } else {
        wanted.iter().map(String::as_str).collect()
    };
    let (known, lacking) = if nextcloud { ("d", "d") } else { ("lp1", "g0") };
    let mut found = String::new();
    let mut absent = String::new();
    for name in names {
        match value(server, path, name) {
            Some(text) => found.push_str(&element(known, name, &text, nextcloud)),
            None => absent.push_str(&element(lacking, name, "", nextcloud)),
        }
    }
    if wanted.is_empty() {
        absent.clear();
    }
    let href = paths::href(server.style, path, server.folders.contains(path));
    let href = words::escape(&href);
    let good = propstat(nextcloud, &found, "200 OK");
    let bad = propstat(nextcloud, &absent, "404 Not Found");
    if nextcloud {
        return format!("<d:response><d:href>{href}</d:href>{good}{bad}</d:response>");
    }
    format!(
        "<D:response xmlns:lp1=\"DAV:\" xmlns:lp2=\"http://apache.org/dav/props/\" \
         xmlns:g0=\"DAV:\">\n<D:href>{href}</D:href>\n{good}{bad}</D:response>\n"
    )
}

fn element(prefix: &str, name: &str, text: &str, nextcloud: bool) -> String {
    let line = if nextcloud { "" } else { "\n" };
    if text.is_empty() {
        return format!("<{prefix}:{name}/>{line}");
    }
    format!("<{prefix}:{name}>{text}</{prefix}:{name}>{line}")
}

fn propstat(nextcloud: bool, props: &str, status: &str) -> String {
    if props.is_empty() {
        return String::new();
    }
    if nextcloud {
        return format!(
            "<d:propstat><d:prop>{props}</d:prop>\
             <d:status>HTTP/1.1 {status}</d:status></d:propstat>"
        );
    }
    format!(
        "<D:propstat>\n<D:prop>\n{props}</D:prop>\n\
         <D:status>HTTP/1.1 {status}</D:status>\n</D:propstat>\n"
    )
}

/// A property's XML, or `None` when the file or folder does not have it.
fn value(server: &Server, path: &str, name: &str) -> Option<String> {
    let file = server.files.get(path);
    let nextcloud = server.style == Style::Nextcloud;
    match name {
        "getetag" if server.style == Style::NoTags => None,
        "getetag" => {
            let folder = || format!("1000-{:x}", server.writes);
            let tag = file.map_or_else(folder, |file| file.tag.clone());
            let quote = if nextcloud { "&quot;" } else { "\"" };
            Some(format!("{quote}{tag}{quote}"))
        },
        "getcontentlength" => file.map(|file| file.size.to_string()),
        "getlastmodified" => Some(words::date(file.map_or(server.now, |file| file.written))),
        "resourcetype" if file.is_some() => Some(String::new()),
        "resourcetype" if nextcloud => Some("<d:collection/>".to_owned()),
        "resourcetype" => Some("<D:collection/>".to_owned()),
        "getcontenttype" if nextcloud => file.map(|_| "application/octet-stream".to_owned()),
        _ => None,
    }
}
