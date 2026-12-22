//! Debug output for the metadata records: presence and counts only, never a name or the
//! content of an unknown state.

use std::fmt;

use super::{Attachment, AttachmentTombstone, OtherRecord};

impl fmt::Debug for Attachment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Attachment")
            .field("id", &self.id)
            .field(
                "name_chars",
                &self.name.as_ref().map(|name| name.chars().count()),
            )
            .field("mime", &self.mime)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("bytes", &self.bytes)
            .field("created", &self.created)
            .field("extra_keys", &self.extra.len())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for AttachmentTombstone {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AttachmentTombstone")
            .field("id", &self.id)
            .field("deleted", &self.deleted)
            .field("extra_keys", &self.extra.len())
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for OtherRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("OtherRecord")
            .field("state", &self.state)
            .field("keys", &self.raw.len())
            .finish_non_exhaustive()
    }
}
