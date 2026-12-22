//! WebP pictures: lossy, lossless and alpha are accepted; animation is refused.

use std::io::Cursor;

use image_webp::{DecodingError, WebPDecoder};

use super::picture::area_bytes;
use super::{Channels, MAX_DECODED_BYTES, Picture, Refusal};

/// Decodes a WebP still picture to 8-bit RGB or RGBA. Metadata chunks are read under the budget.
///
/// # Errors
///
/// Returns the [`Refusal`] for animation, a decoded size over the budget, or damaged data.
pub(super) fn decode(bytes: &[u8]) -> Result<Picture, Refusal> {
    let mut decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|err| map_error(&err))?;
    decoder.set_memory_limit(super::limits::decoder_budget());
    if decoder.is_animated() {
        return Err(Refusal::Animated);
    }
    let (width, height) = decoder.dimensions();
    let channels = Channels::from_alpha(decoder.has_alpha());
    let needed = area_bytes(width, height, channels.count()).ok_or(Refusal::TooLargeDecoded)?;
    if needed > MAX_DECODED_BYTES {
        return Err(Refusal::TooLargeDecoded);
    }
    let size = decoder
        .output_buffer_size()
        .ok_or(Refusal::TooLargeDecoded)?;
    let mut pixels = vec![0; size];
    decoder
        .read_image(&mut pixels)
        .map_err(|err| map_error(&err))?;
    Ok(Picture::new(width, height, channels, pixels))
}

/// Maps a decoder error to a refusal. Decoder messages are dropped: they can echo input.
const fn map_error(err: &DecodingError) -> Refusal {
    if matches!(err, DecodingError::MemoryLimitExceeded) {
        Refusal::TooLargeDecoded
    } else {
        Refusal::Unreadable
    }
}
