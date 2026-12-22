//! PNG writer: 8-bit, the picture's own channels, and its colour profile when one is given.

use std::borrow::Cow;

use png::{BitDepth, ColorType, Info};
use zeroize::Zeroizing;

use super::super::{Channels, Picture, Refusal};

/// The picture as a PNG with no text or metadata chunks.
pub(super) fn encode(
    picture: &Picture,
    profile: Option<&[u8]>,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let mut info = Info::with_size(picture.width(), picture.height());
    info.color_type = match picture.channels() {
        Channels::Rgb => ColorType::Rgb,
        Channels::Rgba => ColorType::Rgba,
    };
    info.bit_depth = BitDepth::Eight;
    info.icc_profile = profile.map(Cow::Borrowed);
    let mut out = Vec::new();
    write_into(&mut out, info, picture.pixels())
        .ok()
        .ok_or(Refusal::CannotWrite)?;
    Ok(Zeroizing::new(out))
}

fn write_into(out: &mut Vec<u8>, info: Info<'_>, data: &[u8]) -> Result<(), png::EncodingError> {
    let encoder = png::Encoder::with_info(out, info)?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(data)?;
    writer.finish()
}
