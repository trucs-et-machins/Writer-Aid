//! WebP: the `EXIF` and `ICCP` chunks of an extended file, read under the decoder's memory limit.

use std::io::Cursor;

use image_webp::WebPDecoder;

use crate::images::limits::decoder_budget;

/// The EXIF block and the ICC profile of a WebP, each if present and readable.
pub(super) fn read(bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let Ok(mut decoder) = WebPDecoder::new(Cursor::new(bytes)) else {
        return (None, None);
    };
    decoder.set_memory_limit(decoder_budget());
    let exif = decoder.exif_metadata().ok().flatten();
    let icc = decoder.icc_profile().ok().flatten();
    (exif, icc)
}
