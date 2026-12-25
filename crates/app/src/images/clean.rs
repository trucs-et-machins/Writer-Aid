//! The entry point: a checked picture's bytes in, a cleaned picture out.

use zeroize::Zeroizing;

use super::decode::{decode, format};
use super::metadata;
use super::output::{self, OutputFormat};
use super::{Refusal, shrink};

/// A picture ready to keep: re-encoded, oriented, shrunk, with no metadata but its profile.
#[derive(Debug)]
pub(crate) struct CleanImage {
    /// The encoded file; wiped on drop.
    pub(crate) bytes: Zeroizing<Vec<u8>>,
    /// The file's format.
    pub(crate) format: OutputFormat,
    /// Width in pixels, after shrinking and orientation.
    pub(crate) width: u32,
    /// Height in pixels, after shrinking and orientation.
    pub(crate) height: u32,
}

/// Cleans a picture: its orientation is applied, it is shrunk to 4096 on its longest side, and it
/// is re-encoded with nothing kept but its colour profile. The input bytes are dropped after
/// they are read, before the pixels are shrunk.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the picture is not accepted.
pub(crate) fn ingest(bytes: impl Into<Zeroizing<Vec<u8>>>) -> Result<CleanImage, Refusal> {
    let bytes: Zeroizing<Vec<u8>> = bytes.into();
    let picture = decode(&bytes)?;
    let source = format(&bytes).ok_or(Refusal::NotAPicture)?;
    let found = metadata::read(&bytes, source);
    drop(bytes);
    let picture = shrink::fit(picture)?;
    let picture = found.orientation.apply(picture)?;
    let profile = found.profile;
    let written = output::write(
        picture,
        profile.as_ref().map(|kept| kept.as_slice()),
        source,
    )?;
    Ok(CleanImage {
        bytes: written.bytes,
        format: written.format,
        width: written.width,
        height: written.height,
    })
}
