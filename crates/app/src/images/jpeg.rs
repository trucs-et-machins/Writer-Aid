//! JPEG pictures: the marker walk refuses by header first, then `jpeg-decoder` decodes 8-bit output.

pub(super) mod walk;

use jpeg_decoder::{Decoder, PixelFormat};

use super::convert::grey_to_rgb;
use super::limits::decoder_budget;
use super::{Channels, Picture, Refusal};

/// Decodes a baseline, extended or progressive 8-bit JPEG with one or three components.
///
/// Refuses from the markers before decoding. Only 8-bit RGB and grey output are accepted, and
/// no colour transform is set by hand: the decoder applies the one the file declares.
///
/// # Errors
///
/// Returns the [`Refusal`] for a JPEG outside the gate or damaged data.
pub(super) fn decode(bytes: &[u8]) -> Result<Picture, Refusal> {
    let frame = walk::inspect(bytes)?;
    decode_framed(bytes, frame)
}

/// Decodes the JPEG whose marker walk gave `frame`, refusing if the decoder's size differs.
pub(super) fn decode_framed(bytes: &[u8], frame: walk::Frame) -> Result<Picture, Refusal> {
    let mut decoder = Decoder::new(bytes);
    decoder.set_max_decoding_buffer_size(decoder_budget());
    decoder.read_info().ok().ok_or(Refusal::Unreadable)?;
    let info = decoder.info().ok_or(Refusal::Unreadable)?;
    if !agrees(frame, info.width, info.height) {
        return Err(Refusal::Unreadable);
    }
    let raw = decoder.decode().ok().ok_or(Refusal::Unreadable)?;
    match info.pixel_format {
        PixelFormat::RGB24 => Ok(Picture::new(frame.width, frame.height, Channels::Rgb, raw)),
        PixelFormat::L8 => Ok(Picture::new(
            frame.width,
            frame.height,
            Channels::Rgb,
            grey_to_rgb(&raw),
        )),
        PixelFormat::L16 | PixelFormat::CMYK32 => Err(Refusal::Unreadable),
    }
}

/// Whether the decoder's header size is the size the marker walk read.
pub(super) fn agrees(frame: walk::Frame, width: u16, height: u16) -> bool {
    u32::from(width) == frame.width && u32::from(height) == frame.height
}
