//! Requests of one account: signed, capped, and none after a refused sign-in.

use std::collections::BTreeMap;

use super::{Account, place, reply, xml};
use crate::dropbox::pace::Paced;
use crate::error::SyncError;
use crate::http::{Http, HttpRequest, HttpResponse};
use crate::layout;

/// The longest listing or other reply that is not a file.
const REPLY_CAP: u64 = 32 << 20;
/// The longest file, as for Dropbox; image blobs have a lower limit.
const FILE_CAP: u64 = 256 << 20;

/// The headers of a `PROPFIND` for one entry alone.
pub(super) const DEPTH_0: [(&str, &str); 2] = [
    ("Depth", "0"),
    ("Content-Type", "application/xml; charset=utf-8"),
];

/// The direct children of one folder, by name.
pub(super) type Children = BTreeMap<String, xml::Found>;

/// What a request carries besides its method and path.
#[derive(Default)]
pub(super) struct Carry<'a> {
    pub(super) headers: &'a [(&'a str, &'a str)],
    pub(super) body: &'a [u8],
    pub(super) cap: Option<u64>,
    pub(super) cut: bool,
}

/// The account, and the HTTP client that acts for it.
pub(super) struct Client<H> {
    http: Paced<H>,
    account: Account,
    refused: bool,
}

impl<H: Http> Client<H> {
    pub(super) const fn new(http: H, account: Account) -> Self {
        Self {
            http: Paced::new(http),
            account,
            refused: false,
        }
    }

    pub(super) const fn account(&self) -> &Account {
        &self.account
    }

    /// Sends `method` for the place path `path`.
    pub(super) fn send(
        &mut self,
        method: &str,
        path: &str,
        carry: &Carry<'_>,
    ) -> Result<HttpResponse, SyncError> {
        let url = self.account.address().url(&place::ours(path));
        self.send_to(method, &url, carry)
    }

    pub(super) fn send_to(
        &mut self,
        method: &str,
        url: &str,
        carry: &Carry<'_>,
    ) -> Result<HttpResponse, SyncError> {
        if self.refused {
            return Err(SyncError::Auth);
        }
        let basic = self.account.basic();
        let mut headers = vec![("Authorization", basic.expose())];
        headers.extend_from_slice(carry.headers);
        let reply = self.http.request(&HttpRequest {
            method,
            url,
            headers: &headers,
            body: carry.body,
            cap: carry.cap.unwrap_or(REPLY_CAP),
            cut: carry.cut,
        })?;
        self.refused = reply.status == 401;
        Ok(reply)
    }

    /// Downloads the place path `path` once.
    pub(super) fn download(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        let cap = if layout::is_blob(path) {
            layout::blob_limit()
        } else {
            FILE_CAP
        };
        let carry = Carry {
            cap: Some(cap),
            ..Carry::default()
        };
        let reply = reply::check(self.send("GET", path, &carry)?, path)?;
        let tag = reply.headers.get("etag").and_then(|text| xml::tag(text));
        match tag {
            Some(tag) if reply.status == 200 => Ok((reply.body, tag)),
            _ => Err(SyncError::unreadable(path, "not answered as a file")),
        }
    }

    /// The direct children of the folder `path`; `None` when there is no such folder.
    pub(super) fn children(&mut self, path: &str) -> Result<Option<Children>, SyncError> {
        let carry = Carry {
            headers: &[
                ("Depth", "1"),
                ("Content-Type", "application/xml; charset=utf-8"),
            ],
            body: xml::ASK,
            ..Carry::default()
        };
        let reply = self.send("PROPFIND", &format!("{path}/"), &carry)?;
        let reply = match reply::check(reply, path) {
            Err(SyncError::NotFound(_)) => return Ok(None),
            checked => checked?,
        };
        if reply.status != 207 {
            return Err(SyncError::Protocol("not a WebDAV listing".to_owned()));
        }
        let place = place::ours(path);
        let place = place.trim_end_matches('/');
        let (mut children, mut itself) = (Children::new(), false);
        for found in xml::entries(&reply.body)? {
            let Some(below) = self.account.address().below(&found.href) else {
                continue;
            };
            match below.strip_prefix(place) {
                Some("") => itself = found.folder && !found.refused,
                Some(rest) => {
                    let name = rest.strip_prefix('/').filter(|name| !name.contains('/'));
                    if let Some(name) = name {
                        children.insert(name.to_owned(), found);
                    }
                },
                None => {},
            }
        }
        if itself {
            Ok(Some(children))
        } else {
            Err(SyncError::Protocol(
                "the listing is of something else".to_owned(),
            ))
        }
    }

    /// Whether the place itself answers now.
    pub(super) fn answers(&mut self) -> bool {
        let carry = Carry {
            headers: &DEPTH_0,
            body: xml::ASK,
            ..Carry::default()
        };
        let reply = self.send("PROPFIND", "", &carry);
        reply.is_ok_and(|reply| reply.status == 207)
    }

    /// Whether the server says that there is no `path`.
    pub(super) fn is_missing(&mut self, path: &str) -> Result<bool, SyncError> {
        let carry = Carry {
            headers: &DEPTH_0,
            body: xml::ASK,
            ..Carry::default()
        };
        Ok(self.send("PROPFIND", path, &carry)?.status == 404)
    }
}
