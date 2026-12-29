//! A minimal blocking HTTP client, so remotes can be tested against in-process fakes.

use std::collections::BTreeMap;
use std::fmt;
use std::time::Duration;

use crate::error::SyncError;

/// Largest response body read, far above any vault file.
const MAX_BODY: u64 = 256 * 1024 * 1024;

/// A response with any status code.
#[derive(Clone, PartialEq, Eq)]
pub struct HttpResponse {
    /// HTTP status code.
    pub status: u16,
    /// Headers by lowercase name.
    pub headers: BTreeMap<String, String>,
    /// The body.
    pub body: Vec<u8>,
}

impl fmt::Debug for HttpResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpResponse")
            .field("status", &self.status)
            .field("headers", &self.headers.keys().collect::<Vec<_>>())
            .field("body_len", &self.body.len())
            .finish()
    }
}

/// A request with any method, as WebDAV needs them.
#[derive(Clone, Copy)]
pub struct HttpRequest<'a> {
    /// The method, such as `PUT` or `PROPFIND`.
    pub method: &'a str,
    /// The address.
    pub url: &'a str,
    /// Headers by name.
    pub headers: &'a [(&'a str, &'a str)],
    /// The body; empty for none.
    pub body: &'a [u8],
    /// The longest reply body accepted, in bytes.
    pub cap: u64,
    /// Announces twice the length of `body`, then breaks the connection off after it: how
    /// the connect test learns what a cut upload does to a file.
    pub cut: bool,
}

impl fmt::Debug for HttpRequest<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HttpRequest")
            .field("method", &self.method)
            .field("body_len", &self.body.len())
            .field("cut", &self.cut)
            .finish_non_exhaustive()
    }
}

/// Sends HTTPS requests: POST for Dropbox, any method for WebDAV.
pub trait Http {
    /// Sends `request` and returns the response, whatever its status; redirects are not
    /// followed. A client that only knows POST refuses.
    ///
    /// # Errors
    /// `Offline` when the server cannot be reached or the request was cut; `Certificate` when
    /// its certificate is not trusted; `Protocol` for a request that cannot be sent or a reply
    /// over the cap.
    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        let _unused = request;
        Err(SyncError::Protocol("only POST is supported".to_owned()))
    }

    /// POSTs `body` to `url` with `headers` and returns the response, whatever its status.
    ///
    /// # Errors
    /// `Offline` when the server cannot be reached; `Protocol` for a request that cannot
    /// be sent.
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError>;

    /// [`Http::post`], refusing a reply whose body is longer than `cap` bytes.
    ///
    /// # Errors
    /// `Protocol` for a reply over `cap`; otherwise as [`Http::post`].
    fn post_capped(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        cap: u64,
    ) -> Result<HttpResponse, SyncError> {
        let response = self.post(url, headers, body)?;
        if !u64::try_from(response.body.len()).is_ok_and(|len| len <= cap) {
            return Err(too_large());
        }
        Ok(response)
    }
}

/// The refusal of a reply longer than the caller allows.
fn too_large() -> SyncError {
    SyncError::Protocol("reply larger than allowed".to_owned())
}

/// [`Http`] over `ureq` and rustls: HTTPS only, timeouts, no redirects, no compression.
#[derive(Debug)]
pub struct UreqHttp {
    agent: ureq::Agent,
}

impl UreqHttp {
    /// A client for HTTPS endpoints.
    pub fn new() -> Self {
        Self::with_https_only(true)
    }

    fn with_https_only(https_only: bool) -> Self {
        let config = ureq::Agent::config_builder()
            .https_only(https_only)
            .http_status_as_error(false)
            .accept_encoding("")
            .user_agent("writer-aid")
            .max_redirects(0)
            .timeout_connect(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(Duration::from_secs(30)))
            .timeout_per_write(Some(Duration::from_secs(30)))
            .timeout_global(Some(Duration::from_secs(300)))
            .build();
        Self {
            agent: config.new_agent(),
        }
    }

    /// Sends a POST and reads at most `cap` body bytes. A declared length over `cap` is
    /// refused before any body is read; the read itself stops at `cap` too.
    fn exchange(
        &self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        cap: u64,
    ) -> Result<HttpResponse, SyncError> {
        let mut request = self.agent.post(url);
        for &(name, value) in headers {
            request = request.header(name, value);
        }
        let mut response = request.send(body).map_err(|err| transport(&err))?;
        let declared = response
            .headers()
            .get("content-length")
            .and_then(|value| value.to_str().ok()?.parse::<u64>().ok());
        if declared.is_some_and(|len| len > cap) {
            return Err(too_large());
        }
        let status = response.status().as_u16();
        let reply_headers = response
            .headers()
            .iter()
            .filter_map(|(name, value)| {
                Some((name.as_str().to_owned(), value.to_str().ok()?.to_owned()))
            })
            .collect();
        let reply_body = response
            .body_mut()
            .with_config()
            .limit(cap)
            .read_to_vec()
            .map_err(|err| transport(&err))?;
        Ok(HttpResponse {
            status,
            headers: reply_headers,
            body: reply_body,
        })
    }
}

impl Default for UreqHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl Http for UreqHttp {
    fn post(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
    ) -> Result<HttpResponse, SyncError> {
        self.exchange(url, headers, body, MAX_BODY)
    }

    fn post_capped(
        &mut self,
        url: &str,
        headers: &[(&str, &str)],
        body: &[u8],
        cap: u64,
    ) -> Result<HttpResponse, SyncError> {
        self.exchange(url, headers, body, cap)
    }
}

/// Network trouble is `Offline`; anything else is a `Protocol` error.
fn transport(err: &ureq::Error) -> SyncError {
    let unreachable = matches!(
        err,
        ureq::Error::Io(_)
            | ureq::Error::Timeout(_)
            | ureq::Error::HostNotFound
            | ureq::Error::ConnectionFailed
            | ureq::Error::ConnectProxyFailed(_)
            | ureq::Error::Tls(_)
            | ureq::Error::Rustls(_)
    );
    if unreachable {
        SyncError::Offline(err.to_string())
    } else {
        SyncError::Protocol(err.to_string())
    }
}

#[cfg(test)]
mod cap_tests;
#[cfg(test)]
mod tests;
