//! Where a WebDAV place is: the address as typed, made safe to use.

use std::fmt;

use crate::encode::push_form;
use crate::error::SyncError;

/// The folder this app makes at the address and never leaves.
const FOLDER: &str = "Writer Aid";
/// Koofr's one address.
const KOOFR: &str = "https://app.koofr.net/dav/Koofr";
/// Where every Nextcloud answers WebDAV for the user who signs in, whatever their folder's name.
pub(super) const NEXTCLOUD: &str = "/remote.php/webdav";
/// Where a page of Nextcloud's own begins in an address copied from a browser.
const NEXTCLOUD_PAGES: [&str; 5] = ["/index.php", "/apps", "/login", "/remote.php", "/settings"];

const NOT_HTTPS: &str = "Writer Aid only uses addresses that start with https://";
const MALFORMED: &str = "that is not a web address. It looks like https://cloud.example.org";
const HAS_USER: &str = "leave the user name and password out of the address";

/// An `https` address without a trailing slash, its path percent-encoded.
#[derive(Clone, PartialEq, Eq)]
pub struct Address {
    /// `https://host` or `https://host:port`.
    origin: String,
    /// Empty, or starting with a slash.
    path: String,
}

impl fmt::Debug for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("<address>")
    }
}

impl Address {
    /// The WebDAV address `typed`, with or without `https://`.
    ///
    /// # Errors
    /// `Address`, saying what is wrong with it.
    pub fn webdav(typed: &str) -> Result<Self, SyncError> {
        let typed = typed.trim();
        let rest = match typed.split_once("://") {
            Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => rest,
            Some(_) => return Err(SyncError::Address(NOT_HTTPS)),
            None => typed,
        };
        let (host, folders) = rest.find('/').map_or((rest, ""), |at| rest.split_at(at));
        if host.contains('@') {
            return Err(SyncError::Address(HAS_USER));
        }
        let odd =
            |ch: char| ch.is_control() || ch.is_whitespace() || matches!(ch, '\\' | '?' | '#');
        if !is_host(host) || folders.chars().any(|ch| odd(ch) && ch != ' ') {
            return Err(SyncError::Address(MALFORMED));
        }
        let steps: Vec<Vec<u8>> = folders
            .split('/')
            .filter(|step| !step.is_empty())
            .map(decoded)
            .collect();
        let up = |step: &Vec<u8>| matches!(step.as_slice(), b"." | b"..") || step.contains(&b'/');
        if steps.iter().any(up) {
            return Err(SyncError::Address(MALFORMED));
        }
        let mut path = String::new();
        for step in &steps {
            path.push('/');
            let text = core::str::from_utf8(step).map_err(|_err| SyncError::Address(MALFORMED))?;
            push_form(&mut path, text);
        }
        Ok(Self {
            origin: format!("https://{}", host.to_ascii_lowercase()),
            path,
        })
    }

    /// The Nextcloud server at `typed`: its front page, or any page of it from a browser.
    ///
    /// # Errors
    /// As [`Address::webdav`].
    pub fn nextcloud(typed: &str) -> Result<Self, SyncError> {
        let page = typed.trim();
        let page = page.split(['?', '#']).next().unwrap_or(page);
        let mut server = Self::webdav(page)?;
        let ends = NEXTCLOUD_PAGES.iter().filter_map(|part| {
            let at = server.path.find(part)?;
            let after = server.path.get(at + part.len()..)?;
            (after.is_empty() || after.starts_with('/')).then_some(at)
        });
        if let Some(end) = ends.min() {
            server.path.truncate(end);
        }
        Ok(server)
    }

    /// The files of the user who signs in to this Nextcloud server.
    #[must_use]
    pub fn nextcloud_files(mut self) -> Self {
        self.path.push_str(NEXTCLOUD);
        self
    }

    /// Koofr's address.
    ///
    /// # Errors
    /// None in practice.
    pub fn koofr() -> Result<Self, SyncError> {
        Self::webdav(KOOFR)
    }

    /// An address without TLS, for a test server on this machine.
    #[cfg(test)]
    pub(crate) fn plain(host: &str, path: &str) -> Self {
        Self {
            origin: format!("http://{host}"),
            path: path.to_owned(),
        }
    }

    /// The address as text, for [`Address::webdav`] to read again.
    pub fn as_text(&self) -> String {
        format!("{}{}", self.origin, self.path)
    }

    /// The page a server names in `url`, on this address: only its path is used, which must be
    /// below this one and plain. `None` for anything else.
    pub(super) fn same(&self, url: &str) -> Option<String> {
        let (scheme, rest) = url.split_once("://")?;
        let path = rest.get(rest.find('/')?..)?;
        let below = path.strip_prefix(self.path.as_str())?;
        let plain =
            |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'/' | b'-' | b'_' | b'.' | b'~');
        let safe = matches!(scheme, "http" | "https")
            && below.starts_with('/')
            && !below.contains("..")
            && below.bytes().all(plain);
        safe.then(|| format!("{}{path}", self.origin))
    }

    /// The URL of `path` below the address; `path` is percent-encoded here.
    pub(super) fn url(&self, path: &str) -> String {
        let mut url = self.as_text();
        for step in path.split('/').filter(|step| !step.is_empty()) {
            url.push('/');
            push_form(&mut url, step);
        }
        if path.ends_with('/') || path.is_empty() {
            url.push('/');
        }
        url
    }

    /// The path below the address that `href` (a path or a whole URL) names, decoded and
    /// without a trailing slash; `None` for one outside. Its server is not looked at: nothing
    /// a server names is ever requested.
    pub(super) fn below(&self, href: &str) -> Option<String> {
        let path = match href.split_once("://") {
            Some((_, rest)) => rest.split_at(rest.find('/')?).1,
            None => href,
        };
        let (path, base) = (decoded(path), decoded(&self.path));
        let path = path.strip_suffix(b"/").unwrap_or(&path);
        let rest = path.strip_prefix(base.as_slice())?;
        let rest = match rest {
            [] => rest,
            [b'/', below @ ..] => below,
            _ => return None,
        };
        core::str::from_utf8(rest).ok().map(str::to_owned)
    }
}

/// The path of `path`, a place path, below the address.
pub(super) fn ours(path: &str) -> String {
    format!("{FOLDER}/{path}")
}

fn is_host(host: &str) -> bool {
    let (name, port) = match host.rsplit_once(':') {
        Some((name, port)) if !port.contains(']') => (name, port),
        _ => (host, "443"),
    };
    let six = name.strip_prefix('[').and_then(|it| it.strip_suffix(']'));
    let plain = six.map_or_else(
        || {
            name.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-'))
        },
        |it| it.bytes().all(|b| b.is_ascii_hexdigit() || b == b':'),
    );
    plain && !name.is_empty() && port.parse::<u16>().is_ok_and(|port| port > 0)
}

/// `text` with `%XX` turned into bytes; anything else stays as it is.
fn decoded(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let [first, tail @ ..] = rest {
        let byte = match rest {
            [b'%', high, low, ..] => core::str::from_utf8(&[*high, *low])
                .ok()
                .filter(|pair| pair.bytes().all(|b| b.is_ascii_hexdigit()))
                .and_then(|pair| u8::from_str_radix(pair, 16).ok()),
            _ => None,
        };
        out.push(byte.unwrap_or(*first));
        rest = if byte.is_some() {
            tail.get(2..).unwrap_or_default()
        } else {
            tail
        };
    }
    out
}

#[cfg(test)]
mod tests;
