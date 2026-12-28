//! Tests of [`UreqHttp`] against a local server.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread;

use super::UreqHttp;
use crate::{Http, SyncError};

const REPLY: &[u8] = b"HTTP/1.1 409 Conflict\r\nContent-Length: 4\r\nX-Probe: yes\r\n\r\npong";

#[test]
fn posts_headers_and_body_and_returns_any_status() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/probe", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0_u8; 1024];
        while !request.ends_with(b"ping") {
            let n = stream.read(&mut chunk).unwrap();
            assert!(n > 0, "request ended early");
            request.extend_from_slice(&chunk[..n]);
        }
        stream.write_all(REPLY).unwrap();
        String::from_utf8(request).unwrap().to_ascii_lowercase()
    });
    let mut http = UreqHttp::with_https_only(false);
    let response = http.post(&url, &[("X-Arg", "1")], b"ping").unwrap();
    assert_eq!(response.status, 409, "status passes through");
    assert_eq!(
        response.headers.get("x-probe").map(String::as_str),
        Some("yes"),
        "header"
    );
    assert_eq!(response.body, b"pong", "body read");
    let shown = format!("{response:?}");
    assert!(
        shown.contains("409") && shown.contains("body_len: 4"),
        "{shown}"
    );
    assert!(!shown.contains("pong"), "debug hides the body");
    let request = server.join().unwrap();
    assert!(request.contains("x-arg: 1"), "custom header sent");
    assert!(
        !request.contains("accept-encoding"),
        "no compressed replies requested"
    );
}

#[test]
fn refuses_plain_http_and_reports_unreachable_servers() {
    let refused = UreqHttp::default().post("http://127.0.0.1:9/x", &[], b"");
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "plain HTTP refused"
    );
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    drop(listener);
    let unreachable = UreqHttp::with_https_only(false).post(&url, &[], b"");
    assert!(
        matches!(unreachable, Err(SyncError::Offline(_))),
        "closed port is offline"
    );
}
