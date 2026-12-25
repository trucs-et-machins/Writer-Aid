//! Size limits per kind, checked before a file is read or written (ADR 0027).

use super::{HEADER_LEN, MAX_ENVELOPE, ObjectKind, TAG_LEN};
use crate::padding::{self, MAX_PAYLOAD};

/// Most content one attachment's metadata holds.
pub(crate) const ATTACHMENT_CONTENT_MAX: usize = 64 << 10;

/// Most content one image blob holds, after cleaning.
pub(crate) const BLOB_CONTENT_MAX: usize = 16 << 20;

/// Largest content `kind` stores; more is refused before anything is written.
pub(crate) const fn content_max(kind: ObjectKind) -> usize {
    match kind {
        ObjectKind::Attachment | ObjectKind::Pin => ATTACHMENT_CONTENT_MAX,
        ObjectKind::Blob => BLOB_CONTENT_MAX,
        ObjectKind::Page
        | ObjectKind::Snapshot
        | ObjectKind::Device
        | ObjectKind::Secret
        | ObjectKind::Relation
        | ObjectKind::Mark => MAX_PAYLOAD,
    }
}

/// Largest envelope file `kind` can have; a longer file is refused before it is read.
pub fn envelope_max(kind: ObjectKind) -> usize {
    match kind {
        ObjectKind::Attachment | ObjectKind::Pin | ObjectKind::Blob => {
            padding::padded_len(content_max(kind))
                .map_or(MAX_ENVELOPE, |padded| HEADER_LEN + padded + TAG_LEN)
        },
        ObjectKind::Page
        | ObjectKind::Snapshot
        | ObjectKind::Device
        | ObjectKind::Secret
        | ObjectKind::Relation
        | ObjectKind::Mark => MAX_ENVELOPE,
    }
}

/// Whether objects of `kind` are written once and never replaced.
pub(crate) const fn write_once(kind: ObjectKind) -> bool {
    matches!(kind, ObjectKind::Blob)
}

#[cfg(test)]
mod tests {
    use super::{ATTACHMENT_CONTENT_MAX, BLOB_CONTENT_MAX, ObjectKind, content_max, envelope_max};
    use crate::envelope::MAX_ENVELOPE;

    #[test]
    fn a_pin_has_the_attachment_cap() {
        assert_eq!(content_max(ObjectKind::Pin), ATTACHMENT_CONTENT_MAX);
        assert_eq!(content_max(ObjectKind::Pin), 64 << 10);
        assert_eq!(
            envelope_max(ObjectKind::Pin),
            envelope_max(ObjectKind::Attachment)
        );
    }

    #[test]
    fn largest_blob_envelope_fits_the_read_bound() {
        assert!(envelope_max(ObjectKind::Blob) > BLOB_CONTENT_MAX);
        assert!(envelope_max(ObjectKind::Blob) <= MAX_ENVELOPE);
        assert_eq!(envelope_max(ObjectKind::Page), MAX_ENVELOPE);
    }
}
