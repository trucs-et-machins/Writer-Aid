//! Any method, a cut upload, and errors that name nobody.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread::{self, JoinHandle};

use super::UreqHttp;
use crate::{Http as _, HttpRequest, SyncError};

/// A server for one connection: answers once `until` arrived, or reads until the end when it is
/// empty. Joins to all it received.
fn server(until: &'static str, reply: &'static [u8]) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/a%20b", listener.local_addr().unwrap());
    let thread = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut got = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            got.extend_from_slice(&chunk[..n]);
            if n == 0 || (!until.is_empty() && got.ends_with(until.as_bytes())) {
                break;
            }
        }
        stream.write_all(reply).unwrap_or_default();
        String::from_utf8(got).unwrap()
    });
    (url, thread)
}

fn request<'a>(method: &'a str, url: &'a str, body: &'a [u8], cut: bool) -> HttpRequest<'a> {
    HttpRequest {
        method,
        url,
        headers: &[("Depth", "1")],
        body,
        cap: 10,
        cut,
    }
}

#[test]
fn sends_any_method_and_never_follows_a_redirect() {
    const MOVED: &[u8] =
        b"HTTP/1.1 302 Found\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n";
    let (url, thread) = server("<x/>", MOVED);
    let mut http = UreqHttp::with_https_only(false);
    let reply = http
        .request(&request("PROPFIND", &url, b"<x/>", false))
        .unwrap();
    assert_eq!(reply.status, 302, "the redirect itself");
    let got = thread.join().unwrap();
    assert!(got.starts_with("PROPFIND /a%20b HTTP/1.1"), "{got}");
    assert!(got.to_ascii_lowercase().contains("depth: 1"), "{got}");
}

#[test]
fn a_reply_over_the_cap_is_refused() {
    const LONG: &[u8] = b"HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n12345678901";
    let (url, thread) = server("\r\n\r\n", LONG);
    let mut http = UreqHttp::with_https_only(false);
    let long = http.request(&request("GET", &url, b"", false));
    assert!(matches!(long, Err(SyncError::Protocol(_))), "{long:?}");
    thread.join().unwrap();
}

#[test]
fn a_cut_upload_announces_more_than_it_sends() {
    let (url, thread) = server("", b"");
    let mut http = UreqHttp::with_https_only(false);
    let cut = http.request(&request("PUT", &url, b"half", true));
    assert!(matches!(cut, Err(SyncError::Offline(_))), "{cut:?}");
    let got = thread.join().unwrap().to_ascii_lowercase();
    assert!(got.contains("content-length: 8"), "{got}");
    assert!(got.ends_with("half"), "{got}");
}

#[test]
fn errors_name_neither_server_nor_user() {
    let mut http = UreqHttp::new();
    for url in [
        "http://127.0.0.1:9/canary-user",
        "https://127.0.0.1:9/canary-user",
        "https://127.0.0.1:9/ canary",
    ] {
        let any = http.request(&request("GET", url, b"", false)).unwrap_err();
        let post = http.post(url, &[], b"").unwrap_err();
        for err in [any, post] {
            assert!(!format!("{err} {err:?}").contains("canary"), "{err:?}");
        }
    }
}
