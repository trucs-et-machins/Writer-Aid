//! Addresses: percent encoding, and which path in the account's folder one means.

use std::fmt::Write as _;

use super::{ADDRESS, Style};

/// Where an address points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    /// Into the account's folder: the decoded path without a slash at the end, and whether
    /// the address ends in one.
    Inside(String, bool),
    /// Elsewhere on the server, by its decoded path.
    Outside(String),
}

/// The scheme and host of [`ADDRESS`].
fn origin() -> &'static str {
    let split = ADDRESS.match_indices('/').nth(2);
    split.map_or(ADDRESS, |(at, _)| ADDRESS.split_at(at).0)
}

/// The path of [`ADDRESS`].
pub(super) fn base() -> &'static str {
    ADDRESS.strip_prefix(origin()).unwrap()
}

/// Reads an absolute address or path. `None` when it is not well formed.
///
/// # Panics
/// When the address is on another origin, which must never see a password, or is not encoded.
pub(super) fn place(address: &str) -> Option<Place> {
    let encoded = if address.starts_with('/') {
        address
    } else {
        address
            .strip_prefix(origin())
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
            .unwrap_or_else(|| panic!("an address on another origin: {address}"))
    };
    let plain = |byte: u8| byte.is_ascii_graphic() && !b"\"<>\\^`{|}?#".contains(&byte);
    assert!(encoded.bytes().all(plain), "not encoded: {address}");
    let path = decode(encoded)?;
    let inside = path
        .strip_prefix(base())
        .filter(|rest| rest.is_empty() || rest.starts_with('/'));
    if path.split('/').any(|part| part == "..") {
        return Some(Place::Outside(path));
    }
    Some(match inside {
        Some(rest) => Place::Inside(rest.trim_matches('/').to_owned(), rest.ends_with('/')),
        None => Place::Outside(path),
    })
}

fn decode(text: &str) -> Option<String> {
    let mut bytes = text.bytes();
    let mut out = Vec::new();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = char::from(bytes.next()?).to_digit(16)?;
            let low = char::from(bytes.next()?).to_digit(16)?;
            out.push(u8::try_from(high * 16 + low).ok()?);
        } else {
            out.push(byte);
        }
    }
    String::from_utf8(out).ok()
}

/// The encoded path of a file or folder on the server, with the characters each server was
/// measured to leave alone.
pub(super) fn href(style: Style, path: &str, folder: bool) -> String {
    let kept: &[u8] = if style == Style::Nextcloud {
        b"/-_.~()@:"
    } else {
        b"/-_.~()@:!$&'*+,;="
    };
    let mut out = base().to_owned();
    if !path.is_empty() {
        out.push('/');
    }
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || kept.contains(&byte) {
            out.push(char::from(byte));
        } else {
            write!(out, "%{byte:02x}").unwrap();
        }
    }
    if folder {
        out.push('/');
    }
    out
}

/// The absolute address of a file or folder.
pub(super) fn address(style: Style, path: &str, folder: bool) -> String {
    format!("{}{}", origin(), href(style, path, folder))
}

/// Base64 with padding, as Basic authentication wants it.
pub(super) fn base64(bytes: &[u8]) -> String {
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let byte = |i: usize| usize::from(chunk.get(i).copied().unwrap_or(0));
        let group = (byte(0) << 16) | (byte(1) << 8) | byte(2);
        for i in 0..4 {
            let letter = char::from(alphabet[(group >> (18 - 6 * i)) & 63]);
            out.push(if i <= chunk.len() { letter } else { '=' });
        }
    }
    out
}
