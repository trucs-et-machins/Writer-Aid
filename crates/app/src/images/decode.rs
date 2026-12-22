use super::{MAX_INPUT_BYTES, Picture, Refusal, jpeg, png, webp};

/// Recognises, checks and decodes an untrusted picture to 8-bit RGB or RGBA.
///
/// The format comes from the bytes only. Animation, CMYK and markup are refused, and the decoded
/// size, including any 8-bit copy, is read from the header before any pixel is decoded.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the bytes are not accepted.
pub(crate) fn decode(bytes: &[u8]) -> Result<Picture, Refusal> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Refusal::TooBig);
    }
    if looks_like_markup(bytes) {
        return Err(Refusal::Svg);
    }
    match format(bytes) {
        Some(Format::Png) => png::decode(bytes),
        Some(Format::Jpeg) => jpeg::decode(bytes),
        Some(Format::WebP) => webp::decode(bytes),
        None => Err(Refusal::NotAPicture),
    }
}

/// The picture formats the gate decodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Format {
    Png,
    Jpeg,
    WebP,
}

/// The format named by the leading bytes (magic numbers), if any.
pub(super) fn format(bytes: &[u8]) -> Option<Format> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some(Format::Jpeg)
    } else if bytes.get(..4) == Some(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        Some(Format::WebP)
    } else {
        None
    }
}

/// Whether the first non-blank bytes (after an optional UTF-8 BOM) open markup.
fn looks_like_markup(bytes: &[u8]) -> bool {
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    body.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'<')
}
