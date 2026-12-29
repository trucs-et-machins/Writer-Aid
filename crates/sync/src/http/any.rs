//! Requests with any method, and uploads broken off on purpose.

use std::fmt;
use std::io::{self, Read};

use super::{HttpResponse, received, transport};
use crate::error::SyncError;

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

/// Sends `request` through `agent`; redirects are not followed.
pub(super) fn send(
    agent: &ureq::Agent,
    request: &HttpRequest<'_>,
) -> Result<HttpResponse, SyncError> {
    let mut built = ureq::http::Request::builder()
        .method(request.method)
        .uri(request.url);
    for &(name, value) in request.headers {
        built = built.header(name, value);
    }
    let sent = if request.cut {
        let announced = request.body.len().saturating_mul(2).to_string();
        let mut reader = Cut(request.body);
        let body = ureq::SendBody::from_reader(&mut reader);
        let whole = built.header("Content-Length", announced).body(body);
        agent.run(whole.map_err(|_err| unsendable())?)
    } else if request.body.is_empty() && request.method != "PUT" {
        agent.run(built.body(()).map_err(|_err| unsendable())?)
    } else {
        agent.run(built.body(request.body).map_err(|_err| unsendable())?)
    };
    received(sent.map_err(|err| transport(&err))?, request.cap)
}

/// The refusal of a request that is not valid HTTP; the library's words could name the server.
fn unsendable() -> SyncError {
    SyncError::Protocol("the request could not be built".to_owned())
}

/// A body that fails where it should go on, so the connection breaks.
struct Cut<'a>(&'a [u8]);

impl Read for Cut<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(io::Error::from(io::ErrorKind::BrokenPipe)),
            n => Ok(n),
        }
    }
}
