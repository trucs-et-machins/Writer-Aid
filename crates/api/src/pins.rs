//! Why a pin was refused (ADR 0029). A fixed word per reason: never a title, a label or a
//! position.

use serde::{Deserialize, Serialize};

/// Why a page cannot take a pin right now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PageGone {
    /// The page is not on this device yet; sync brings it.
    NotHere,
    /// The page is in the trash.
    Trashed,
    /// The page was purged.
    Purged,
}

/// Why a pin was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PinRefusal {
    /// The map already holds 200 pins; only a new pin is refused.
    MapFull,
    /// The position is outside the picture (0 to 10 000 on each axis).
    OutsideImage,
    /// The label is over 80 characters.
    LabelTooLong,
    /// The linked page cannot take a pin.
    PageUnavailable(PageGone),
}
