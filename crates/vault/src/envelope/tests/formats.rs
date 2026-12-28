//! Telling the envelopes of another format from this folder's own and from other files.

use super::{PAGE, key, seal};
use crate::envelope::is_other_format;
use crate::format::Format;

#[test]
fn only_an_envelope_of_another_format_is_told_apart() {
    let own = seal(&key(7), &PAGE, b"a page").unwrap();
    for (bytes, format, other) in [
        (own.as_slice(), Format::V2, false),
        (own.as_slice(), Format::V3, true),
        (b"WAV3 a re-keyed one", Format::V2, true),
        (b"WAV9 a newer one", Format::V3, true),
        (b"no envelope at all", Format::V2, false),
        (b"", Format::V2, false),
    ] {
        let start = bytes.get(..4).unwrap_or_default();
        assert_eq!(
            is_other_format(bytes, format),
            other,
            "{start:?} in {format:?}"
        );
    }
}
