//! JPEG writer: 4:4:4 chroma, the given quality, and the colour profile when one is given.

use jpeg_encoder::{ColorType, Encoder, SamplingFactor};
use zeroize::Zeroizing;

use super::super::{Channels, Picture, Refusal};

/// The RGB picture as a JPEG at `quality`, with no EXIF, XMP, comment or other segment.
pub(super) fn encode(
    picture: &Picture,
    profile: Option<&[u8]>,
    quality: u8,
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    if picture.channels() != Channels::Rgb {
        return Err(Refusal::CannotWrite);
    }
    let width = u16::try_from(picture.width())
        .ok()
        .ok_or(Refusal::CannotWrite)?;
    let height = u16::try_from(picture.height())
        .ok()
        .ok_or(Refusal::CannotWrite)?;
    let mut out = Vec::new();
    let mut encoder = Encoder::new(&mut out, quality);
    encoder.set_sampling_factor(SamplingFactor::R_4_4_4);
    if let Some(profile) = profile {
        encoder
            .add_icc_profile(profile)
            .ok()
            .ok_or(Refusal::CannotWrite)?;
    }
    encoder
        .encode(picture.pixels(), width, height, ColorType::Rgb)
        .ok()
        .ok_or(Refusal::CannotWrite)?;
    Ok(Zeroizing::new(out))
}
