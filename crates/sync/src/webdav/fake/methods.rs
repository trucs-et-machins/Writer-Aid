//! The methods that read and write files.

use super::serve::Call;
use super::{HttpResponse, Server, Style, conditions, listing, paths, tree, words};

/// Carries out the request's method.
pub(super) fn serve(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    if let Some(refused) = slashes(server, call) {
        return refused;
    }
    match call.method {
        "GET" => get(server, call),
        "PUT" => put(server, call),
        "DELETE" => delete(server, call),
        "MKCOL" => mkcol(server, call),
        "MOVE" => rename(server, call),
        "PROPFIND" => listing::propfind(server, call),
        other => words::error(server.style, 405, other),
    }
}

/// Apache sends a folder named without its slash on to the right name, whatever the method,
/// and refuses a file named with one. Nextcloud takes both.
fn slashes(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    let status = misnamed(server, &call.path, call.slash)?;
    if status == 301 {
        let mut moved = words::error(server.style, status, &call.path);
        let to = paths::address(server.style, &call.path, true);
        moved.headers.insert("location".to_owned(), to);
        return Some(moved);
    }
    let status = if call.method == "GET" { 404 } else { status };
    Some(words::error(server.style, status, &call.path))
}

/// The status Apache gives a name whose slash does not fit what is there.
fn misnamed(server: &Server, path: &str, slash: bool) -> Option<u16> {
    if server.style == Style::Nextcloud {
        return None;
    }
    if !slash && server.folders.contains(path) {
        return Some(301);
    }
    (tree::inside_file(server, path) || slash && server.files.contains_key(path)).then_some(400)
}

fn get(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    let style = server.style;
    let missing = listing::in_gap(server, &call.path) || !tree::exists(server, &call.path);
    if missing && style != Style::Nextcloud {
        return words::error(style, 404, &call.path);
    }
    if let Some(refused) = conditions::refusal(server, call) {
        return refused;
    }
    if missing {
        return words::error(style, 404, &call.path);
    }
    tree::notice(server, &call.path);
    let Some(file) = server.files.get(&call.path) else {
        let page = b"<html><body>a folder</body></html>";
        return words::reply(200, &[("content-type", "text/html")], page);
    };
    let modified = words::date(file.written);
    let mut reply = words::reply(200, &[("last-modified", &modified)], &file.bytes);
    let fresh = server.now.saturating_sub(file.written) < 1000;
    let tag = match style {
        Style::NoTags => return reply,
        Style::Nextcloud => return told(reply, &file.tag),
        Style::Apache | Style::NoIf | Style::Blind | Style::IgnoresCreate => &file.tag,
    };
    let weak = if fresh { "W/" } else { "" };
    let tag = format!("{weak}\"{tag}\"");
    reply.headers.insert("etag".to_owned(), tag);
    reply
}

/// Adds the two headers in which Nextcloud tells a tag.
fn told(mut reply: HttpResponse, tag: &str) -> HttpResponse {
    for name in ["etag", "oc-etag"] {
        reply.headers.insert(name.to_owned(), format!("\"{tag}\""));
    }
    reply
}

fn put(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    let style = server.style;
    let onto_folder = server.folders.contains(&call.path);
    if onto_folder && style != Style::Nextcloud {
        return words::error(style, 409, &call.path);
    }
    if let Some(refused) = conditions::refusal(server, call) {
        return refused;
    }
    let above = tree::parent(&call.path);
    if onto_folder || server.files.contains_key(above) {
        return words::error(style, 409, &call.path);
    }
    if !server.folders.contains(above) {
        return words::error(style, server.missing_parent, above);
    }
    if call.cut {
        if style == Style::Nextcloud {
            tree::cut(server, &call.path, call.body);
        }
        return words::error(style, 400, &call.path);
    }
    let raced = conditions::any(call);
    write(server, &call.path, raced, |server| {
        tree::store(server, &call.path, call.body);
    })
}

/// Does a write whose conditions hold, with what others do just before and after it.
fn write(
    server: &mut Server,
    path: &str,
    raced: bool,
    act: impl FnOnce(&mut Server),
) -> HttpResponse {
    let status = if tree::exists(server, path) { 204 } else { 201 };
    if raced && let Some(change) = server.between.pop_front() {
        tree::apply(server, change);
    }
    act(server);
    let ours = server.tag(path);
    if raced && let Some(change) = server.after.pop_front() {
        tree::apply(server, change);
    }
    let last = server.tag(path).filter(|_| server.lying_tag);
    let reply = words::reply(status, &[], b"");
    match last.or(ours) {
        Some(tag) if server.style == Style::Nextcloud => told(reply, &tag),
        _ => reply,
    }
}

fn delete(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    let style = server.style;
    let missing = !tree::exists(server, &call.path);
    if missing && style != Style::Nextcloud {
        return words::error(style, 404, &call.path);
    }
    if let Some(refused) = conditions::refusal(server, call) {
        return refused;
    }
    if missing {
        return words::error(style, 404, &call.path);
    }
    if call.path.is_empty() {
        return words::error(style, 403, "the account's folder");
    }
    tree::remove(server, &call.path);
    words::reply(204, &[], b"")
}

fn mkcol(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    if tree::exists(server, &call.path) {
        return words::error(server.style, 405, &call.path);
    }
    if !server.folders.contains(tree::parent(&call.path)) {
        return words::error(server.style, 409, &call.path);
    }
    server.folders.insert(call.path.clone());
    words::reply(201, &[], b"")
}

fn rename(server: &mut Server, call: &Call<'_>) -> HttpResponse {
    let to = match destination(server, call) {
        Ok(to) => to,
        Err(status) => return words::error(server.style, status, "Destination"),
    };
    if let Some(refused) = rename_refusal(server, call, to) {
        return refused;
    }
    let ours = tree::branch(server, &call.path);
    write(server, to, true, |server| {
        tree::remove(server, &call.path);
        tree::place(server, to, ours);
    })
}

/// Where a `MOVE` goes. Apache wants a whole address, Nextcloud takes a path too.
fn destination<'a>(server: &Server, call: &'a Call<'_>) -> Result<&'a str, u16> {
    let nextcloud = server.style == Style::Nextcloud;
    let Some(header) = call.headers.get("destination") else {
        return Err(if nextcloud { 500 } else { 400 });
    };
    if header.starts_with('/') && !nextcloud {
        return Err(400);
    }
    call.to_path().map(String::as_str).ok_or(403)
}

/// The checks of a `MOVE`, in the order each server makes them.
fn rename_refusal(server: &Server, call: &Call<'_>, to: &str) -> Option<HttpResponse> {
    let style = server.style;
    let refused = |status| Some(words::error(style, status, to));
    let conditions = || conditions::refusal(server, call);
    let missing = !tree::exists(server, &call.path);
    let homeless = !server.folders.contains(tree::parent(to));
    let inside = tree::below(to, &call.path).is_some();
    let same = call.path == to || to.is_empty();
    let ignores = [Style::Blind, Style::IgnoresCreate].contains(&style);
    let keep = !ignores
        && call
            .headers
            .get("overwrite")
            .is_some_and(|value| value == "F");
    let taken = keep && tree::exists(server, to);
    if style == Style::Nextcloud {
        return conditions().or_else(|| match () {
            () if server.files.contains_key(tree::parent(to)) => refused(415),
            () if homeless => refused(409),
            () if same => refused(403),
            () if taken => refused(412),
            () if missing => refused(404),
            () if inside => refused(409),
            () => None,
        });
    }
    if missing {
        return refused(404);
    }
    let slash = matches!(call.to, Some(paths::Place::Inside(_, true)));
    if let Some(status) = misnamed(server, to, slash) {
        return refused(status);
    }
    if same {
        return refused(403);
    }
    conditions().or_else(|| match () {
        () if inside => refused(403),
        () if taken => refused(412),
        () if homeless => refused(500),
        () => None,
    })
}
