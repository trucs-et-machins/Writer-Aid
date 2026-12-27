//! The entry point: a checked picture's bytes in, a cleaned picture out.

use zeroize::Zeroizing;

use super::decode::{decode, format};
use super::metadata;
use super::output::{self, OutputFormat};
use super::progress::Progress;
use super::{Refusal, shrink};

/// The percent at which the picture is decoded.
const DECODED: u8 = 15;
/// The percent at which it is shrunk; writing it takes the rest.
const SHRUNK: u8 = 88;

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
/// they are read, before the pixels are shrunk. `report` hears the percent done, on this
/// thread: never going down, each value once, 100 only at the end.
///
/// # Errors
///
/// Returns the [`Refusal`] that says why the picture is not accepted.
pub(crate) fn ingest(
    bytes: impl Into<Zeroizing<Vec<u8>>>,
    report: &dyn Fn(u8),
) -> Result<CleanImage, Refusal> {
    let progress = Progress::new(report);
    let bytes: Zeroizing<Vec<u8>> = bytes.into();
    let picture = decode(&bytes)?;
    let source = format(&bytes).ok_or(Refusal::NotAPicture)?;
    let found = metadata::read(&bytes, source);
    drop(bytes);
    progress.at(DECODED);
    let picture = shrink::fit(picture, &|done, total| {
        progress.within((DECODED, SHRUNK), done, total);
    })?;
    progress.at(SHRUNK);
    let picture = found.orientation.apply(picture)?;
    let profile = found.profile;
    let written = output::write(
        picture,
        profile.as_ref().map(|kept| kept.as_slice()),
        source,
        &progress,
    )?;
    progress.finish();
    Ok(CleanImage {
        bytes: written.bytes,
        format: written.format,
        width: written.width,
        height: written.height,
    })
}
