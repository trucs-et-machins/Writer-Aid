//! PNG: the `eXIf` chunk and the `iCCP` profile, read from the header. Text chunks are skipped.
//! The profile is inflated under twice the profile limit; `keep_profile` then enforces the limit.

use std::io::Cursor;

use crate::images::limits::MAX_PROFILE_BYTES;

/// The EXIF block and the ICC profile of a PNG, each if present and readable.
pub(super) fn read(bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    let limits = png::Limits {
        bytes: 2 * MAX_PROFILE_BYTES,
    };
    let mut decoder = png::Decoder::new_with_limits(Cursor::new(bytes), limits);
    decoder.set_ignore_text_chunk(true);
    let Ok(reader) = decoder.read_info() else {
        return (None, None);
    };
    let info = reader.info();
    (
        info.exif_metadata.as_ref().map(|block| block.to_vec()),
        info.icc_profile.as_ref().map(|profile| profile.to_vec()),
    )
}
