//! Test headers of format 3, combined as the app does (ADR 0020). A retired passphrase
//! stays in the header with a `-` before it, as its tombstone does in a real one.

use std::collections::BTreeSet;

use wa_vault::HeaderMerge;
use wa_vault::fsx::write_atomic;

use super::{Kept, Key, passphrases};
use crate::SyncError;
use crate::layout::HEADER;

type Entries = BTreeSet<Vec<u8>>;

fn retired(entry: &[u8]) -> Vec<u8> {
    [b"-", entry].concat()
}

/// Everything either header holds, without the passphrases one of them retired.
fn join(ours: &[u8], theirs: &[u8]) -> Entries {
    let all: Entries = passphrases(ours)
        .union(&passphrases(theirs))
        .cloned()
        .collect();
    let stays = all.iter().filter(|it| !all.contains(&retired(it)));
    stays.cloned().collect()
}

fn bytes(entries: Entries) -> Vec<u8> {
    entries.into_iter().collect::<Vec<_>>().join(&b',')
}

/// The header `old` after its passphrases gave way to `new`.
pub(super) fn changed(sink: &Kept, old: &[u8], new: &[u8]) -> Vec<u8> {
    if !sink.format_3 {
        return new.to_vec();
    }
    let gone = passphrases(old).into_iter().map(|it| {
        if it.starts_with(b"-") {
            it
        } else {
            retired(&it)
        }
    });
    bytes(gone.chain([new.to_vec()]).collect())
}

/// Both headers changed: their join, which needs the key.
pub(super) fn join_header(
    sink: &Kept,
    ours: &[u8],
    theirs: &[u8],
) -> Result<HeaderMerge, SyncError> {
    with_key(sink, ours, theirs)?;
    let joined = join(ours, theirs);
    Ok(if joined == passphrases(ours) {
        HeaderMerge::Ours
    } else if joined == passphrases(theirs) {
        HeaderMerge::Theirs
    } else {
        HeaderMerge::Both(bytes(joined))
    })
}

/// The join, if installing `theirs` would undo what `ours` knows.
pub(super) fn answer_header(
    sink: &Kept,
    ours: &[u8],
    theirs: &[u8],
) -> Result<Option<Vec<u8>>, SyncError> {
    with_key(sink, ours, theirs)?;
    let joined = join(ours, theirs);
    Ok((joined != passphrases(theirs)).then(|| bytes(joined)))
}

/// Without the key ours only takes in what theirs brings, and the join waits.
fn with_key(sink: &Kept, ours: &[u8], theirs: &[u8]) -> Result<(), SyncError> {
    if sink.key == Key::Open {
        return Ok(());
    }
    let wide = passphrases(ours)
        .union(&passphrases(theirs))
        .cloned()
        .collect();
    if wide != passphrases(ours) {
        let file = sink.root.join(HEADER);
        write_atomic(&file, &bytes(wide)).map_err(|err| SyncError::io(&file, err))?;
    }
    Err(SyncError::conflict(HEADER))
}
