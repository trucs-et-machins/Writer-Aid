//! Output rules: JPEG in gives JPEG; PNG or WebP in gives PNG, or JPEG when an opaque picture is
//! over 8 MiB as PNG. A JPEG over 8 MiB steps down through the fallback qualities.

mod alpha;
mod jpeg;
mod png;

use zeroize::Zeroizing;

use super::decode::Format;
use super::limits::{JPEG_FALLBACKS, JPEG_QUALITY, MAX_OUTPUT_BYTES};
use super::{Channels, Picture, Refusal};

/// The format a cleaned picture is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputFormat {
    /// Lossless 8-bit PNG, RGB or RGBA.
    Png,
    /// 8-bit JPEG at 4:4:4, RGB.
    Jpeg,
}

/// Writes `picture` (already shrunk and oriented) in the format the rules pick for `source`.
///
/// # Errors
///
/// Returns [`Refusal::TransparentTooLarge`] for a picture with real transparency over 8 MiB as
/// PNG, and [`Refusal::CannotWrite`] if an encoder fails.
pub(super) fn write(
    picture: Picture,
    profile: Option<&[u8]>,
    source: Format,
) -> Result<(OutputFormat, Zeroizing<Vec<u8>>), Refusal> {
    let picture = alpha::drop_opaque(picture);
    if source == Format::Jpeg {
        return Ok((OutputFormat::Jpeg, jpeg_within_rules(&picture, profile)?));
    }
    let png = png::encode(&picture, profile)?;
    if png.len() <= MAX_OUTPUT_BYTES {
        return Ok((OutputFormat::Png, png));
    }
    if picture.channels() == Channels::Rgba {
        return Err(Refusal::TransparentTooLarge);
    }
    drop(png);
    Ok((OutputFormat::Jpeg, jpeg_within_rules(&picture, profile)?))
}

/// The JPEG at [`JPEG_QUALITY`], or the first fallback quality that fits, or the last one tried.
fn jpeg_within_rules(
    picture: &Picture,
    profile: Option<&[u8]>,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    choose_jpeg(|quality| jpeg::encode(picture, profile, quality))
}

/// Tries [`JPEG_QUALITY`], then each of [`JPEG_FALLBACKS`] while the output is over 8 MiB. A
/// photograph is never refused for size, so the last quality is kept even when it is still over.
pub(super) fn choose_jpeg(
    mut encode: impl FnMut(u8) -> Result<Zeroizing<Vec<u8>>, Refusal>,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let mut bytes = encode(JPEG_QUALITY)?;
    for quality in JPEG_FALLBACKS {
        if bytes.len() <= MAX_OUTPUT_BYTES {
            break;
        }
        bytes = encode(quality)?;
    }
    Ok(bytes)
}
