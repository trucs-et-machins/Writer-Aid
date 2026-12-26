//! Output rules: JPEG in gives JPEG; PNG or WebP in gives PNG, or JPEG when an opaque picture is
//! over 8 MiB as PNG. A JPEG over 8 MiB steps down through the fallback qualities, then shrinks.

mod alpha;
mod jpeg;
mod png;

use zeroize::Zeroizing;

use super::decode::Format;
use super::limits::{JPEG_FALLBACKS, JPEG_QUALITY, MAX_OUTPUT_BYTES};
use super::progress::Progress;
use super::shrink;
use super::{Channels, Picture, Refusal};

/// The format a cleaned picture is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OutputFormat {
    /// Lossless 8-bit PNG, RGB or RGBA.
    Png,
    /// 8-bit JPEG at 4:4:4, RGB.
    Jpeg,
}

/// A written picture: its format, its bytes and its final size.
#[derive(Debug)]
pub(super) struct Written {
    /// The format of `bytes`.
    pub(super) format: OutputFormat,
    /// The encoded file; wiped on drop.
    pub(super) bytes: Zeroizing<Vec<u8>>,
    /// Width of the written picture, after any shrinking.
    pub(super) width: u32,
    /// Height of the written picture, after any shrinking.
    pub(super) height: u32,
}

/// Writes `picture` (already oriented) in the format the rules pick for `source`. Each try that
/// is too large brings `progress` closer to its end.
///
/// # Errors
///
/// Returns [`Refusal::TransparentTooLarge`] for a picture with real transparency over 8 MiB as
/// PNG, and [`Refusal::CannotWrite`] if an encoder fails.
pub(super) fn write(
    picture: Picture,
    profile: Option<&[u8]>,
    source: Format,
    progress: &Progress<'_>,
) -> Result<Written, Refusal> {
    let picture = alpha::drop_opaque(picture);
    if source != Format::Jpeg {
        if let png::Encoded::Fits(bytes) = png::encode_within(&picture, profile, MAX_OUTPUT_BYTES)?
        {
            let (width, height) = (picture.width(), picture.height());
            return Ok(Written {
                format: OutputFormat::Png,
                bytes,
                width,
                height,
            });
        }
        if picture.channels() == Channels::Rgba {
            return Err(Refusal::TransparentTooLarge);
        }
        progress.closer();
    }
    let (picture, bytes) = fit_jpeg(picture, profile, MAX_OUTPUT_BYTES, progress)?;
    Ok(Written {
        format: OutputFormat::Jpeg,
        bytes,
        width: picture.width(),
        height: picture.height(),
    })
}

/// A JPEG of `picture` within `limit` bytes, with the picture as it was written. The quality
/// ladder comes first. While the JPEG is still over `limit` at the last quality, the longest side
/// goes to three quarters of its size (from the picture in memory) and the JPEG is encoded again
/// at the last quality. Each step makes the file smaller, so the loop ends; a picture is never
/// refused for size, and a picture of one pixel is kept as it is.
///
/// # Errors
///
/// Returns [`Refusal::CannotWrite`] if an encoder fails.
pub(super) fn fit_jpeg(
    picture: Picture,
    profile: Option<&[u8]>,
    limit: usize,
    progress: &Progress<'_>,
) -> Result<(Picture, Zeroizing<Vec<u8>>), Refusal> {
    let last = JPEG_FALLBACKS
        .iter()
        .last()
        .copied()
        .unwrap_or(JPEG_QUALITY);
    let mut current = picture;
    let mut bytes = choose_jpeg(|quality| {
        let bytes = jpeg::encode(&current, profile, quality)?;
        if bytes.len() > limit {
            progress.closer();
        }
        Ok(bytes)
    })?;
    while bytes.len() > limit {
        let longest = current.width().max(current.height());
        let side = u32::try_from(u64::from(longest) * 3 / 4)
            .unwrap_or(longest)
            .max(1);
        if side >= longest {
            break;
        }
        current = shrink::fit_within(current, side, &|_done, _total| {})?;
        bytes = jpeg::encode(&current, profile, last)?;
        progress.closer();
    }
    Ok((current, bytes))
}

/// Tries [`JPEG_QUALITY`], then each of [`JPEG_FALLBACKS`] while the output is over the limit.
/// The last quality is kept even when it is still over.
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
