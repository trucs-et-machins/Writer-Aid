//! PNG pictures: expanded to 8-bit RGB or RGBA, animation refused, sizes read from the header.

use std::io::Cursor;

use png::{BitDepth, ColorType, Decoder, DecodingError, Limits, Reader, Transformations};

use super::convert::{grey_alpha_to_rgba, grey_to_rgb, sixteen_to_eight};
use super::limits::decoder_budget;
use super::picture::area_bytes;
use super::{Channels, MAX_DECODED_BYTES, Picture, Refusal};

/// Decodes a PNG. Palettes, low bit depths and transparency colours are expanded by the decoder;
/// 16-bit samples are rounded to 8 bits here. Text and metadata chunks are not read.
///
/// # Errors
///
/// Returns the [`Refusal`] for animation, a decoded size over the budget, or damaged data.
pub(super) fn decode(bytes: &[u8]) -> Result<Picture, Refusal> {
    let mut reader = open(bytes)?;
    if reader.info().animation_control().is_some() {
        return Err(Refusal::Animated);
    }
    let (color, depth) = reader.output_color_type();
    let sixteen = depth == BitDepth::Sixteen;
    let (width, height) = (reader.info().width, reader.info().height);
    let copy = needs_copy(color, sixteen).then(|| Channels::from_alpha(has_alpha(color)));
    let source = check_budget(reader.output_buffer_size(), width, height, copy)?;
    let mut buffer = vec![0; source];
    reader
        .next_frame(&mut buffer)
        .map_err(|err| map_error(&err))?;
    let (channels, pixels) = to_eight_bit(buffer, color, sixteen)?;
    Ok(Picture::new(width, height, channels, pixels))
}

/// Reads the header under the budget, with text and iCCP chunks skipped unread (never inflated).
///
/// The profile is not read here; a later change that needs it will read it with its own limit.
///
/// # Errors
///
/// Returns the [`Refusal`] for damaged headers.
pub(super) fn open(bytes: &[u8]) -> Result<Reader<Cursor<&[u8]>>, Refusal> {
    let limits = Limits {
        bytes: decoder_budget(),
    };
    let mut decoder = Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_transformations(Transformations::EXPAND);
    decoder.set_ignore_text_chunk(true);
    decoder.set_ignore_iccp_chunk(true);
    decoder.read_info().map_err(|err| map_error(&err))
}

/// Whether the decoded colour type carries an alpha channel.
const fn has_alpha(color: ColorType) -> bool {
    matches!(color, ColorType::Rgba | ColorType::GrayscaleAlpha)
}

/// Whether an 8-bit copy is made: any 16-bit sample, or any grey picture expanded to RGB.
const fn needs_copy(color: ColorType, sixteen: bool) -> bool {
    sixteen || matches!(color, ColorType::Grayscale | ColorType::GrayscaleAlpha)
}

/// Checks the source buffer and its 8-bit copy against the budget, before any allocation.
fn check_budget(
    source: Option<usize>,
    width: u32,
    height: u32,
    copy: Option<Channels>,
) -> Result<usize, Refusal> {
    let source = source.ok_or(Refusal::TooLargeDecoded)?;
    let copy = match copy {
        Some(channels) => {
            area_bytes(width, height, channels.count()).ok_or(Refusal::TooLargeDecoded)?
        },
        None => 0,
    };
    let total = u64::try_from(source)
        .ok()
        .and_then(|bytes| bytes.checked_add(copy))
        .ok_or(Refusal::TooLargeDecoded)?;
    if total > MAX_DECODED_BYTES {
        return Err(Refusal::TooLargeDecoded);
    }
    Ok(source)
}

/// Turns the decoded samples into 8-bit RGB or RGBA.
fn to_eight_bit(
    buffer: Vec<u8>,
    color: ColorType,
    sixteen: bool,
) -> Result<(Channels, Vec<u8>), Refusal> {
    let channels = Channels::from_alpha(has_alpha(color));
    let eight = if sixteen {
        sixteen_to_eight(&buffer)
    } else {
        buffer
    };
    match color {
        ColorType::Rgb | ColorType::Rgba => Ok((channels, eight)),
        ColorType::Grayscale => Ok((Channels::Rgb, grey_to_rgb(&eight))),
        ColorType::GrayscaleAlpha => Ok((Channels::Rgba, grey_alpha_to_rgba(&eight))),
        ColorType::Indexed => Err(Refusal::Unreadable),
    }
}

/// Maps a decoder error to a refusal. Decoder messages are dropped: they can echo input.
const fn map_error(err: &DecodingError) -> Refusal {
    if matches!(err, DecodingError::LimitsExceeded) {
        Refusal::TooLargeDecoded
    } else {
        Refusal::Unreadable
    }
}
