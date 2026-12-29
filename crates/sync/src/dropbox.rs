//! Dropbox HTTP API remote for an App folder, and the `OAuth2` PKCE sign-in it needs.

mod api;
mod listed;
mod oauth;
pub(crate) mod pace;
pub(crate) mod secret;

#[cfg(test)]
mod cap_tests;
#[cfg(test)]
pub(crate) mod fake;
#[cfg(test)]
mod refusal_tests;
#[cfg(test)]
mod server_tests;
#[cfg(test)]
mod tests;

use std::fmt;

pub use oauth::{Pkce, authorize_url, exchange_code, refresh};
pub use secret::{AccessToken, RefreshToken, Tokens};

use crate::error::{RemoteError, SyncError};
use crate::http::{Http, HttpResponse};
use crate::remote::{Expect, Remote, RemoteEntry};
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR};
use listed::Listed;
use pace::Paced;
use secret::Secret;

/// Listing pages followed before the server counts as misbehaving.
const MAX_PAGES: usize = 100_000;
/// How often a listing is begun before it waits for a later round.
const LISTING_TRIES: usize = 3;

/// A [`Remote`] in the App folder of one Dropbox account.
///
/// Vault paths map to App-folder paths: `pages/x.wa` is `/pages/x.wa`. Lists only the
/// format folder ([`FORMAT_DIR`]); of the rest it only looks for other formats' headers.
/// The access token is fetched with the refresh token on first use and refreshed once
/// when it expires. Nothing is sent before the time Dropbox names when it limits requests.
pub struct DropboxRemote<H> {
    http: Paced<H>,
    app_key: String,
    refresh_token: RefreshToken,
    access: Option<AccessToken>,
}

impl<H: Http> DropboxRemote<H> {
    /// Connects with the app key and a refresh token from [`exchange_code`].
    pub fn new(http: H, app_key: &str, refresh_token: RefreshToken) -> Self {
        Self {
            http: Paced::new(http),
            app_key: app_key.to_owned(),
            refresh_token,
            access: None,
        }
    }

    /// Sends a request with the access token, refreshing it once on a 401.
    fn call(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        self.call_with(url, headers, body, None)
    }

    /// [`Self::call`]; with `cap`, a reply longer than that is refused.
    fn call_with(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        cap: Option<u64>,
    ) -> Result<HttpResponse, SyncError> {
        let post = Post { url, headers, body };
        if let Some(access) = &self.access {
            let response = send(&mut self.http, access, &post, cap)?;
            if response.status != 401 {
                return Ok(response);
            }
        }
        let access = refresh(&mut self.http, &self.app_key, &self.refresh_token)?;
        let response = send(&mut self.http, &access, &post, cap)?;
        self.access = Some(access);
        if response.status == 401 {
            Err(SyncError::Auth)
        } else {
            Ok(response)
        }
    }

    /// What is in the folder `path` (`""`: the App folder); nothing if it is missing. A
    /// listing cut short is begun again, never taken for the whole.
    fn entries(&mut self, path: &str, recursive: bool) -> Result<Vec<api::Entry>, SyncError> {
        for _ in 0..LISTING_TRIES {
            if let Some(listed) = self.listing(path, recursive)? {
                return Ok(listed.into_entries());
            }
        }
        Err(SyncError::Offline("the listing kept changing".to_owned()))
    }

    /// One try to list `path`; `None` when Dropbox gave up its cursor, or the folder went
    /// meanwhile.
    fn listing(&mut self, path: &str, recursive: bool) -> Result<Option<Listed>, SyncError> {
        let mut url = api::LIST;
        let mut body = api::list_arg(path, recursive);
        let mut listed = Listed::default();
        for _ in 0..MAX_PAGES {
            let response = self.call(url, &api::JSON, body.as_bytes())?;
            if url == api::LIST_CONTINUE && api::is_reset(&response) {
                return Ok(None);
            }
            let response = match api::check(response, path) {
                Err(SyncError::NotFound(_)) if url == api::LIST => return Ok(Some(listed)),
                Err(SyncError::NotFound(_)) => return Ok(None),
                other => other?,
            };
            let page: api::ListPage = api::parse(&response.body, "listing")?;
            listed.follow(page.entries);
            if !page.has_more {
                return Ok(Some(listed));
            }
            url = api::LIST_CONTINUE;
            body = api::cursor_arg(&page.cursor);
        }
        Err(SyncError::Protocol("listing never ends".to_owned()))
    }

    /// Whether the file `path` may be there, without downloading it. Only a genuine
    /// `not_found` or another kind of entry means absent: a refusal such as
    /// `restricted_content` may hide a header, so it counts as there. Being offline or
    /// signed out is an error.
    fn exists(&mut self, path: &str) -> Result<bool, SyncError> {
        match self.rpc(api::METADATA, &api::metadata_arg(path), path) {
            Ok(response) => Ok(api::may_be_file(&response.body)),
            Err(SyncError::NotFound(_)) => Ok(false),
            Err(err @ (SyncError::Offline(_) | SyncError::Auth)) => Err(err),
            Err(_) => Ok(true),
        }
    }

    /// Calls a JSON endpoint and checks the status.
    fn rpc(&mut self, url: &str, body: &str, path: &str) -> Result<HttpResponse, SyncError> {
        let response = self.call(url, &api::JSON, body.as_bytes())?;
        api::check(response, path)
    }
}

/// One request: where it goes, its headers and its body.
struct Post<'a> {
    url: &'a str,
    headers: &'a [(&'a str, &'a str)],
    body: &'a [u8],
}

fn send(
    http: &mut dyn Http,
    access: &AccessToken,
    post: &Post<'_>,
    cap: Option<u64>,
) -> Result<HttpResponse, SyncError> {
    let bearer = Secret::bearer(access.secret());
    let mut all = Vec::with_capacity(post.headers.len() + 1);
    all.push(("Authorization", bearer.expose()));
    all.extend_from_slice(post.headers);
    match cap {
        Some(cap) => http.post_capped(post.url, &all, post.body, cap),
        None => http.post(post.url, &all, post.body),
    }
}

/// The most a download of `path` may read: the largest envelope of an image blob. Other
/// files have the general limit of the HTTP layer.
fn download_cap(path: &str) -> Option<u64> {
    crate::layout::is_blob(path).then(crate::layout::blob_limit)
}

impl<H> fmt::Debug for DropboxRemote<H> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DropboxRemote")
            .field("app_key", &self.app_key)
            .field("has_access_token", &self.access.is_some())
            .finish_non_exhaustive()
    }
}

impl<H: Http> Remote for DropboxRemote<H> {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, RemoteError> {
        let mut found = api::files(self.entries(&format!("/{FORMAT_DIR}"), true)?);
        found.extend(api::files(self.entries(&format!("/{FORMAT3_DIR}"), true)?));
        let (root_header, headers) = api::others(self.entries("", false)?);
        found.extend(root_header);
        let listed = format!("{FORMAT3_DIR}/");
        for header in headers
            .into_iter()
            .filter(|header| !header.starts_with(&listed))
        {
            if self.exists(&format!("/{header}"))? {
                found.push(RemoteEntry::unreadable(header));
            }
        }
        Ok(found)
    }

    /// A download Dropbox refuses or answers oddly is `Unreadable`: that one file waits.
    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), RemoteError> {
        let arg = api::download_arg(path);
        let cap = download_cap(path);
        let response = self.call_with(api::DOWNLOAD, &[("Dropbox-API-Arg", &arg)], &[], cap)?;
        let only_this = |err: SyncError| {
            if let SyncError::Protocol(reason) = &err {
                return SyncError::unreadable(path, reason);
            }
            err
        };
        let response = api::check(response, path).map_err(only_this)?;
        let meta = response
            .headers
            .get("dropbox-api-result")
            .map(String::as_bytes);
        let meta = api::parse::<api::Meta>(meta.unwrap_or_default(), "download metadata");
        Ok((response.body, meta.map_err(only_this)?.rev))
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, RemoteError> {
        let arg = api::upload_arg(path, expect);
        let headers = [
            ("Dropbox-API-Arg", arg.as_str()),
            ("Content-Type", "application/octet-stream"),
        ];
        let response = api::check(self.call(api::UPLOAD, &headers, bytes)?, path)?;
        let meta: api::Meta = api::parse(&response.body, "upload reply")?;
        Ok(meta.rev)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), RemoteError> {
        let body = api::delete_arg(path, rev);
        self.rpc(api::DELETE, &body, path)?;
        Ok(())
    }
}
