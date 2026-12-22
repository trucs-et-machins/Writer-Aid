use std::io::Cursor;

use image::codecs::jpeg::JpegDecoder;
use image::codecs::png::PngDecoder;
use image::codecs::webp::WebPDecoder;
use image::{DynamicImage, ImageDecoder, ImageError, ImageFormat, Limits};

use super::jpeg;
use super::{MAX_DECODED_BYTES, MAX_INPUT_BYTES, Refusal};

/// Recognises, checks and decodes an untrusted picture to 8-bit RGB or RGBA.
///
/// The format comes from the bytes only. Animation and CMYK are refused from the headers, and
/// the decoded size is read from the header before any pixel is decoded.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the bytes are not accepted.
pub fn decode(bytes: &[u8]) -> Result<DynamicImage, Refusal> {
    if bytes.len() > MAX_INPUT_BYTES {
        return Err(Refusal::TooBig);
    }
    if looks_like_markup(bytes) {
        return Err(Refusal::Svg);
    }
    match image::guess_format(bytes) {
        Ok(ImageFormat::Png) => decode_png(bytes),
        Ok(ImageFormat::Jpeg) => decode_jpeg(bytes),
        Ok(ImageFormat::WebP) => decode_webp(bytes),
        _ => Err(Refusal::NotAPicture),
    }
}

/// Whether the first non-blank bytes (after an optional UTF-8 BOM) open markup.
fn looks_like_markup(bytes: &[u8]) -> bool {
    let body = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    body.iter().find(|byte| !byte.is_ascii_whitespace()) == Some(&b'<')
}

fn decode_png(bytes: &[u8]) -> Result<DynamicImage, Refusal> {
    let decoder = PngDecoder::new(Cursor::new(bytes)).map_err(|err| map_error(&err))?;
    if decoder.is_apng().map_err(|err| map_error(&err))? {
        return Err(Refusal::Animated);
    }
    decode_checked(decoder)
}

fn decode_webp(bytes: &[u8]) -> Result<DynamicImage, Refusal> {
    let decoder = WebPDecoder::new(Cursor::new(bytes)).map_err(|err| map_error(&err))?;
    if decoder.has_animation() {
        return Err(Refusal::Animated);
    }
    decode_checked(decoder)
}

fn decode_jpeg(bytes: &[u8]) -> Result<DynamicImage, Refusal> {
    if jpeg::components(bytes) == Some(4) {
        return Err(Refusal::Cmyk);
    }
    let decoder = JpegDecoder::new(Cursor::new(bytes)).map_err(|err| map_error(&err))?;
    decode_checked(decoder)
}

/// Applies the size limit from the header, then decodes and converts to 8-bit.
fn decode_checked(mut decoder: impl ImageDecoder) -> Result<DynamicImage, Refusal> {
    let mut limits = Limits::no_limits();
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    decoder.set_limits(limits).map_err(|err| map_error(&err))?;
    if decoder.total_bytes() > MAX_DECODED_BYTES {
        return Err(Refusal::TooLargeDecoded);
    }
    let image = DynamicImage::from_decoder(decoder).map_err(|err| map_error(&err))?;
    Ok(to_8bit(image))
}

/// Keeps 8-bit RGB or RGBA; 16-bit and grey sources are converted by `image`.
fn to_8bit(image: DynamicImage) -> DynamicImage {
    if image.color().has_alpha() {
        DynamicImage::ImageRgba8(image.into_rgba8())
    } else {
        DynamicImage::ImageRgb8(image.into_rgb8())
    }
}

/// Maps a decoder error to a refusal. Decoder messages are dropped: they can echo input.
const fn map_error(err: &ImageError) -> Refusal {
    if matches!(err, ImageError::Limits(_)) {
        Refusal::TooLargeDecoded
    } else {
        Refusal::Unreadable
    }
}
