//! What the output may keep from a picture: its orientation (from the EXIF block) and its colour
//! profile. Nothing else is read, so nothing else can be written.

mod jpeg;
mod png;
mod webp;

use zeroize::Zeroizing;

use super::decode::Format;
use super::limits::MAX_PROFILE_BYTES;
use super::orient::Orientation;

/// The two things kept from a picture.
pub(super) struct Found {
    /// The orientation to apply; 1 when there is none or it is unreadable.
    pub(super) orientation: Orientation,
    /// The colour profile, when it is an RGB profile of at most 1 MiB; wiped on drop.
    pub(super) profile: Option<Zeroizing<Vec<u8>>>,
}

/// Reads the orientation and colour profile of a picture of a known `format`. Never fails: a
/// damaged block or profile is simply not kept.
pub(super) fn read(bytes: &[u8], format: Format) -> Found {
    let (exif, icc) = match format {
        Format::Jpeg => jpeg::read(bytes),
        Format::Png => png::read(bytes),
        Format::WebP => webp::read(bytes),
    };
    Found {
        orientation: exif.map_or(Orientation::stored(), |block| {
            Orientation::from_tiff(tiff_part(&block))
        }),
        profile: keep_profile(icc.map(Zeroizing::new)),
    }
}

/// The TIFF part of an EXIF block, with the `Exif\0\0` prefix when there is one.
fn tiff_part(block: &[u8]) -> &[u8] {
    block.strip_prefix(b"Exif\0\0").unwrap_or(block)
}

/// Keeps a profile of at most [`MAX_PROFILE_BYTES`] whose colour space is RGB. A grey or CMYK
/// profile is dropped, because the output is always RGB.
fn keep_profile(icc: Option<Zeroizing<Vec<u8>>>) -> Option<Zeroizing<Vec<u8>>> {
    icc.filter(|profile| {
        profile.len() <= MAX_PROFILE_BYTES
            && profile.get(16..20).is_some_and(|space| space == b"RGB ")
    })
}
