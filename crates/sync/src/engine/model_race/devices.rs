//! What the race world asks about headers, operations and devices.

use super::super::model::Op;
use crate::testkit::Replica;

/// The format of `vault.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Headers {
    Format2,
    Format3,
}

/// Operations that may destroy a text, as in the model.
pub(super) const fn destroys(op: &Op) -> bool {
    matches!(op, Op::LoseRemote(_))
        || takes_from_a_device(op) && !matches!(op, Op::LoseLocalHeader(_))
}

/// Losses on a device. Writes under way land before them: one that lands later can write
/// over a text whose only other copy was lost here (`limits.rs`).
pub(super) const fn takes_from_a_device(op: &Op) -> bool {
    matches!(
        op,
        Op::LoseLocal(..)
            | Op::LoseLocalHeader(_)
            | Op::Restore(..)
            | Op::Clone(..)
            | Op::Rejoin(_)
    )
}

/// A view of the same files as `device`, on which its writer can act during a round.
pub(super) fn stand_in(device: &Replica) -> Replica {
    let name = device.root.file_name().unwrap().to_str().unwrap();
    let mut view = Replica::joining(device.root.parent().unwrap(), name);
    view.kept.key = device.kept.key;
    view.kept.starts = device.kept.starts;
    view.kept.format_3 = device.kept.format_3;
    view
}
