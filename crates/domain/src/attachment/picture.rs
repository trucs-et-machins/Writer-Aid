//! Where a picture stands on this device, as a map shows it: one pure function over what the
//! metadata says and what the cheap file checks found.

use super::AttachmentRecord;

/// What the cheap file checks found for the blob of a picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlobFile {
    /// No file of that id in `blobs/`.
    Absent,
    /// A file is there. Whether it opens is not known yet.
    Present,
    /// Somebody opened it earlier and it did not open.
    Damaged,
}

/// The state of a picture on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureState {
    /// The metadata is live and the bytes are here.
    Here,
    /// The metadata is live but the bytes are not here yet, or the record is not here yet.
    NotYet,
    /// A gone marker: the writer removed the picture.
    Removed,
    /// The bytes are here but do not open.
    Damaged,
}

/// The state of a picture from its metadata record and its blob.
///
/// Pure: no file is opened and nothing is decrypted here. `Damaged` is reported only for a
/// blob the caller has already tried to open and that did not open; unlock never opens
/// blobs, so after unlock a present file reads as `Here` until somebody reads it. A gone
/// marker is `Removed` whatever the blob holds. A record of an unknown state cannot show
/// the picture, so it reads as `NotYet`. A blob with no record (it can arrive before its
/// metadata) reads as `NotYet` too.
pub const fn picture_state(record: Option<&AttachmentRecord>, blob: BlobFile) -> PictureState {
    match record {
        Some(AttachmentRecord::Gone(_)) => PictureState::Removed,
        Some(AttachmentRecord::Live(_)) => match blob {
            BlobFile::Absent => PictureState::NotYet,
            BlobFile::Present => PictureState::Here,
            BlobFile::Damaged => PictureState::Damaged,
        },
        Some(AttachmentRecord::Other(_)) | None => PictureState::NotYet,
    }
}
