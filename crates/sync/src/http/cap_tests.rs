//! `post_capped` refuses an oversize reply, by its declared length and while reading.

use std::io::{Read as _, Write as _};
use std::net::TcpListener;
use std::thread;
use std::time::{Duration, Instant};

use super::UreqHttp;
use crate::{Http, SyncError};

/// Serves one connection: reads the request, then writes `reply` and closes.
fn serve(reply: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/x", listener.local_addr().unwrap());
    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = [0_u8; 1024];
        let _read = stream.read(&mut request);
        let _sent = stream.write_all(&reply);
    });
    url
}

fn body(len: usize) -> Vec<u8> {
    vec![b'x'; len]
}

#[test]
fn refuses_a_declared_length_over_the_cap_before_reading_the_body() {
    let mut head = b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n".to_vec();
    head.extend(body(1000));
    let url = serve(head);
    let refused = UreqHttp::with_https_only(false).post_capped(&url, &[], b"", 100);
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "declared 1000 over cap 100 is refused"
    );
}

#[test]
fn a_declared_length_over_the_cap_is_refused_before_the_body_is_read() {
    let url = {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/x", listener.local_addr().unwrap());
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = [0_u8; 1024];
            let _read = stream.read(&mut request);
            let _sent = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n");
            thread::sleep(Duration::from_secs(5));
        });
        url
    };
    let started = Instant::now();
    let refused = UreqHttp::with_https_only(false).post_capped(&url, &[], b"", 100);
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "refused on the declared length"
    );
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "refused without waiting for the body"
    );
}

#[test]
fn stops_reading_a_body_without_a_length_at_the_cap() {
    let mut reply = b"HTTP/1.1 200 OK\r\nConnection: close\r\n\r\n".to_vec();
    reply.extend(body(5000));
    let url = serve(reply);
    let refused = UreqHttp::with_https_only(false).post_capped(&url, &[], b"", 100);
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "an unbounded body over cap 100 is refused"
    );
}

#[test]
fn passes_a_reply_within_the_cap() {
    let mut reply = b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n".to_vec();
    reply.extend(body(100));
    let url = serve(reply);
    let response = UreqHttp::with_https_only(false)
        .post_capped(&url, &[], b"", 100)
        .unwrap();
    assert_eq!(response.body.len(), 100, "a reply at the cap is read");
}

#[test]
fn a_reply_without_a_cap_of_its_own_may_declare_256_mib_and_no_more() {
    let declare = |len: u64| {
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {len}\r\n\r\n");
        let url = serve(head.into_bytes());
        UreqHttp::with_https_only(false).post(&url, &[], b"")
    };
    let largest = 268_435_456;
    let cut_off = declare(largest);
    assert!(
        matches!(cut_off, Err(SyncError::Offline(_))),
        "accepted, then the connection ended: {cut_off:?}"
    );
    let refused = declare(largest + 1);
    assert!(
        matches!(refused, Err(SyncError::Protocol(_))),
        "refused by its length: {refused:?}"
    );
}
