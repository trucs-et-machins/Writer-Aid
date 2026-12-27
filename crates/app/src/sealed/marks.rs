//! What the last unlock found out about the captures it kept (WB-75): their ids, in a
//! device-local file of each slot. The counts so stay true across a lock and a restart. A
//! file that does not read marks nothing, and the next unlock writes it again.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use wa_domain::PageId;
use wa_vault::fsx;

use super::files::{self, Waiting};
use crate::error::AppError;
use crate::files as json;
use crate::paths::Paths;

/// The file of the marks, in the slot's `local/`.
pub(crate) const FILE: &str = "inbox-unreadable.json";

/// The captures of one slot that the last unlock kept.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Marks {
    /// Damaged: the key of their slot does not open them. The writer may remove these.
    pub(crate) damaged: BTreeSet<PageId>,
    /// Kept for another reason, which a later unlock may get over; never offered for removal.
    pub(crate) other: BTreeSet<PageId>,
}

impl Marks {
    /// The marks of `slot`; none if there are none.
    pub(crate) fn load(slot: &Paths) -> Self {
        json::read_or_default(&slot.local().join(FILE), "the marks of kept captures")
    }

    /// Marks each of `found` as kept for a reason other than damage.
    pub(crate) fn all_other(found: &[Waiting]) -> Self {
        Self {
            damaged: BTreeSet::new(),
            other: found.iter().map(|waiting| waiting.id).collect(),
        }
    }

    /// How many captures are marked.
    pub(crate) fn len(&self) -> usize {
        self.damaged.len().saturating_add(self.other.len())
    }

    /// Keeps these marks for `slot`, in place of its earlier ones. A failure is logged: the
    /// captures then count as waiting until an unlock can write it.
    pub(crate) fn save(&self, slot: &Paths) {
        let file = slot.local().join(FILE);
        let saved = if self.len() == 0 {
            fsx::remove_optional(&file).map_err(AppError::from)
        } else {
            json::write_json(&file, self)
        };
        if let Err(err) = saved {
            log::warn!("which captures were kept could not be noted: {err}");
        }
    }
}

/// Marks capture `id`, moved to `slot` unopened: `damaged` if the key it was sealed for was
/// there and did not open it.
pub(super) fn add(slot: &Paths, id: PageId, damaged: bool) {
    let mut marks = Marks::load(slot);
    if damaged {
        marks.damaged.insert(id);
    } else {
        marks.other.insert(id);
    }
    marks.save(slot);
}

/// The captures on this device, by what the last unlock found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Tally {
    /// Waiting for an unlock.
    pub(crate) waiting: usize,
    /// Kept by the last unlock, the damaged ones included.
    pub(crate) unreadable: usize,
    /// Damaged: the writer may remove them.
    pub(crate) damaged: usize,
}

impl Tally {
    /// Every capture file, whatever its state.
    pub(crate) const fn all(self) -> usize {
        self.waiting.saturating_add(self.unreadable)
    }
}

/// Counts the captures in the slot in use and in every older slot.
///
/// # Errors
/// I/O errors reading the inbox folders.
pub(crate) fn tally(paths: &Paths) -> Result<Tally, AppError> {
    let mut tally = Tally::default();
    for slot in slots(paths) {
        let found = files::captures(&slot.inbox())?;
        if found.is_empty() {
            continue;
        }
        let marks = Marks::load(&slot);
        for waiting in found {
            let damaged = marks.damaged.contains(&waiting.id);
            if damaged || marks.other.contains(&waiting.id) {
                tally.unreadable = tally.unreadable.saturating_add(1);
                tally.damaged = tally.damaged.saturating_add(usize::from(damaged));
            } else {
                tally.waiting = tally.waiting.saturating_add(1);
            }
        }
    }
    Ok(tally)
}

/// The slot in use, then every older one.
pub(super) fn slots(paths: &Paths) -> Vec<Paths> {
    let mut slots = vec![paths.at(paths.slot())];
    slots.extend(paths.older());
    slots
}
