//! What happens to a request before and after its method is carried out.

use std::collections::BTreeMap;

use super::paths::{self, Place};
use super::{HttpRequest, HttpResponse, Server, Style, SyncError, USER, methods, words};

/// A request, read.
pub(super) struct Call<'a> {
    pub(super) method: &'a str,
    /// The path in the account's folder.
    pub(super) path: String,
    /// Whether the address ended in a slash.
    pub(super) slash: bool,
    /// Where a `MOVE` goes.
    pub(super) to: Option<Place>,
    /// Headers by lowercase name.
    pub(super) headers: BTreeMap<String, String>,
    pub(super) body: &'a [u8],
    pub(super) cut: bool,
}

impl Call<'_> {
    /// The path a `MOVE` goes to, inside the account's folder.
    pub(super) fn to_path(&self) -> Option<&String> {
        match &self.to {
            Some(Place::Inside(path, _)) => Some(path),
            Some(Place::Outside(_)) | None => None,
        }
    }
}

/// Answers one request.
pub(super) fn answer(
    server: &mut Server,
    request: &HttpRequest<'_>,
) -> Result<HttpResponse, SyncError> {
    let headers = read_headers(request.headers);
    let place = paths::place(request.url);
    let logged = match &place {
        Some(Place::Inside(path, _) | Place::Outside(path)) => path.clone(),
        None => request.url.to_owned(),
    };
    server.requests.push((request.method.to_owned(), logged));
    let reply = match gate(server, &headers) {
        Some(refused) => refused,
        None => route(server, request, place, headers),
    };
    let reply_lost = lose(server, request.method, reply.status);
    if request.cut || reply_lost {
        return Err(SyncError::Offline("connection broken off".to_owned()));
    }
    if !u64::try_from(reply.body.len()).is_ok_and(|len| len <= request.cap) {
        return Err(SyncError::Protocol("reply larger than allowed".to_owned()));
    }
    Ok(reply)
}

/// The headers by lowercase name.
///
/// # Panics
/// When one is not plain ASCII or the sign-in is missing: a fault of the client.
fn read_headers(headers: &[(&str, &str)]) -> BTreeMap<String, String> {
    let lowercase = headers.iter().map(|&(name, value)| {
        assert!(
            value.bytes().all(|b| b == b' ' || b.is_ascii_graphic()),
            "header {name} is not plain ASCII"
        );
        (name.to_ascii_lowercase(), value.to_owned())
    });
    let read: BTreeMap<_, _> = lowercase.collect();
    let signed_in = read.contains_key("authorization");
    assert!(signed_in, "a request without sign-in");
    read
}

/// Answers that do not depend on the path.
fn gate(server: &mut Server, headers: &BTreeMap<String, String>) -> Option<HttpResponse> {
    if let Some(status) = server.statuses.pop_front() {
        return Some(refuse(server, status));
    }
    if let Some((status, html)) = server.page {
        let kind = [("content-type", "text/html; charset=utf-8")];
        return Some(words::reply(status, &kind, html.as_bytes()));
    }
    if let Some(to) = &server.redirect {
        return Some(words::reply(302, &[("location", to)], b""));
    }
    if server.wrong_tries >= 10 {
        return Some(refuse(server, 429));
    }
    let pair = paths::base64(format!("{USER}:{}", server.password).as_bytes());
    if headers["authorization"] != format!("Basic {pair}") {
        server.wrong_tries += 1;
        return Some(refuse(server, 401));
    }
    None
}

/// A bare refusal, with the headers that belong to its status.
fn refuse(server: &Server, status: u16) -> HttpResponse {
    let mut reply = words::error(server.style, status, "refused");
    let mut add = |name: &str, value: String| reply.headers.insert(name.to_owned(), value);
    if let Some(seconds) = server.retry_after.filter(|_| [429, 503].contains(&status)) {
        add("retry-after", seconds.to_string());
    }
    if status == 401 {
        add("www-authenticate", "Basic realm=\"WebDAV\"".to_owned());
    }
    reply
}

/// Answers for one path, then its method.
fn route(
    server: &mut Server,
    request: &HttpRequest<'_>,
    place: Option<Place>,
    headers: BTreeMap<String, String>,
) -> HttpResponse {
    let (path, slash) = match place {
        Some(Place::Inside(path, slash)) => (path, slash),
        Some(Place::Outside(path)) => return words::error(server.style, 404, &path),
        None => return words::error(server.style, 400, request.url),
    };
    let to = headers.get("destination").and_then(|to| paths::place(to));
    let call = Call {
        method: request.method,
        path,
        slash,
        to,
        headers,
        body: request.body,
        cut: request.cut,
    };
    refused_path(server, &call).unwrap_or_else(|| methods::serve(server, &call))
}

fn refused_path(server: &Server, call: &Call<'_>) -> Option<HttpResponse> {
    let reading = ["GET", "PROPFIND"].contains(&call.method);
    let applies = |status: u16| !(reading && [413, 507].contains(&status));
    for path in [Some(&call.path), call.to_path()].into_iter().flatten() {
        let status = server.refuse.get(path).copied();
        if let Some(status) = status.filter(|status| applies(*status)) {
            return Some(refuse(server, status));
        }
        let locks = server.style == Style::Nextcloud && call.method != "PROPFIND";
        if locks && server.busy.contains(path) {
            return Some(words::error(server.style, 423, path));
        }
    }
    let (longest, status) = server.limit?;
    (call.body.len() > longest && call.method == "PUT").then(|| refuse(server, status))
}

/// Whether the reply to a write that was done gets lost.
fn lose(server: &mut Server, method: &str, status: u16) -> bool {
    let done = [201, 204].contains(&status);
    if !done {
        return false;
    }
    if server.lost_on == Some(method) {
        server.lost_on = None;
        return true;
    }
    std::mem::take(&mut server.lost_reply)
}
