//! Reads a picked file: regular files only, at most 25 MiB, kind checked from the first bytes.

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use wa_api::PictureRefusal;
use wa_vault::Zeroizing;

use crate::images::{MAX_INPUT_BYTES, Refusal, recognise};

/// Reads the picture at `path`. A path that is not a regular file is refused before it is
/// opened, so a pipe is never waited on.
pub(crate) fn from_path(path: &Path) -> Result<Zeroizing<Vec<u8>>, PictureRefusal> {
    let meta = fs::metadata(path).map_err(|_err| PictureRefusal::Unreadable)?;
    check_size(&meta)?;
    let file = File::open(path).map_err(|_err| PictureRefusal::Unreadable)?;
    from_file(file)
}

/// Reads an open file: a desktop file, or an Android content descriptor.
pub(crate) fn from_file(file: File) -> Result<Zeroizing<Vec<u8>>, PictureRefusal> {
    let meta = file.metadata().map_err(|_err| PictureRefusal::Unreadable)?;
    check_size(&meta)?;
    read_capped(file, meta.len())
}

/// Refuses what is not a regular file, and a file already over the limit.
fn check_size(meta: &fs::Metadata) -> Result<(), PictureRefusal> {
    if !meta.is_file() {
        return Err(PictureRefusal::Unreadable);
    }
    if meta.len() > u64::try_from(MAX_INPUT_BYTES).unwrap_or(u64::MAX) {
        return Err(PictureRefusal::TooBig);
    }
    Ok(())
}

/// The buffer a read fills: reserved once at the largest size a picture may have, so reading
/// never reallocates (a reallocation would leave an unwiped copy of the bytes behind).
pub(crate) fn buffer() -> Zeroizing<Vec<u8>> {
    Zeroizing::new(Vec::with_capacity(MAX_INPUT_BYTES + 1))
}

/// Reads into a new [`buffer`]. Reads at most 25 MiB + 1 bytes. Refuses a file over the limit,
/// and one whose length changed while it was read (`expected` is its length when it was
/// opened; 0 when unknown).
pub(crate) fn read_capped(
    source: impl Read,
    expected: u64,
) -> Result<Zeroizing<Vec<u8>>, PictureRefusal> {
    let mut bytes = buffer();
    read_into(&mut bytes, source, expected)?;
    Ok(bytes)
}

/// Reads `source` into `bytes` under the rules of [`read_capped`].
pub(crate) fn read_into(
    bytes: &mut Vec<u8>,
    source: impl Read,
    expected: u64,
) -> Result<(), PictureRefusal> {
    bytes.clear();
    let limit = u64::try_from(MAX_INPUT_BYTES).unwrap_or(u64::MAX) + 1;
    let read = source
        .take(limit)
        .read_to_end(bytes)
        .map_err(|_err| PictureRefusal::Unreadable)?;
    if read > MAX_INPUT_BYTES {
        return Err(PictureRefusal::TooBig);
    }
    let read = u64::try_from(read).unwrap_or(u64::MAX);
    if expected != 0 && read != expected {
        return Err(PictureRefusal::Unreadable);
    }
    recognise(bytes).map_err(wire)
}

/// The wire form of a gate refusal.
pub(crate) const fn wire(refusal: Refusal) -> PictureRefusal {
    match refusal {
        Refusal::TooBig => PictureRefusal::TooBig,
        Refusal::NotAPicture => PictureRefusal::NotAPicture,
        Refusal::Svg => PictureRefusal::Svg,
        Refusal::Animated => PictureRefusal::Animated,
        Refusal::Cmyk => PictureRefusal::Cmyk,
        Refusal::TooLargeDecoded | Refusal::TooLargeProgressive => PictureRefusal::TooLargeDecoded,
        Refusal::TransparentTooLarge => PictureRefusal::TransparentTooBig,
        Refusal::UnsupportedJpeg
        | Refusal::TooManyScans
        | Refusal::Unreadable
        | Refusal::CannotWrite => PictureRefusal::Unreadable,
    }
}

#[cfg(test)]
mod tests {
    use super::{Refusal, wire};
    use wa_api::PictureRefusal;

    #[test]
    fn every_gate_refusal_maps_to_one_wire_refusal() {
        let mapped = [
            (Refusal::TooBig, PictureRefusal::TooBig),
            (Refusal::NotAPicture, PictureRefusal::NotAPicture),
            (Refusal::Svg, PictureRefusal::Svg),
            (Refusal::Animated, PictureRefusal::Animated),
            (Refusal::Cmyk, PictureRefusal::Cmyk),
            (Refusal::TooLargeDecoded, PictureRefusal::TooLargeDecoded),
            (
                Refusal::TooLargeProgressive,
                PictureRefusal::TooLargeDecoded,
            ),
            (
                Refusal::TransparentTooLarge,
                PictureRefusal::TransparentTooBig,
            ),
            (Refusal::UnsupportedJpeg, PictureRefusal::Unreadable),
            (Refusal::TooManyScans, PictureRefusal::Unreadable),
            (Refusal::Unreadable, PictureRefusal::Unreadable),
            (Refusal::CannotWrite, PictureRefusal::Unreadable),
        ];
        for (refusal, wire_form) in mapped {
            assert_eq!(wire(refusal), wire_form, "{refusal:?}");
        }
    }
}
