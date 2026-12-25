//! Why a pin was refused (ADR 0029). A fixed word per reason: never a title, a label or a
//! position.

use serde::{Deserialize, Serialize};
use wa_domain::{PageId, PinId};

use crate::Call;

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

/// A pin's place, as the writer sets it: the map, the page it points at and where it sits.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinDraft {
    /// The map the pin sits on.
    pub map: PageId,
    /// The page the pin points at.
    pub page: PageId,
    /// Horizontal position, 0 to 10 000 (in 1/10 000 of the picture's width).
    pub x: u32,
    /// Vertical position, 0 to 10 000 (in 1/10 000 of the picture's height).
    pub y: u32,
    /// Short text next to the pin; empty when none.
    #[serde(default)]
    pub label: String,
}

/// One pin of a map, as shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinView {
    /// The pin's id.
    pub id: PinId,
    /// Horizontal position, 0 to 10 000.
    pub x: u16,
    /// Vertical position, 0 to 10 000.
    pub y: u16,
    /// Short text next to the pin.
    pub label: String,
    /// The page the pin points at.
    pub page: PageId,
    /// That page's title.
    pub page_title: String,
    /// Why the page cannot be opened; absent when it can.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gone: Option<PageGone>,
    /// Whether the pin is a copy kept from a conflict.
    pub conflict: bool,
    /// The pin a conflict copy was made from, when recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub of: Option<PinId>,
}

/// Adds a pin (no `id`), or changes the pin `id` when `base` is the draft the writer started
/// from. Answers the saved pin's id.
///
/// Errors: `NotFound`, `Pin(..)` refusals, `Conflict`, `Unsupported` while pictures are off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinSave {
    /// The pin to change, or none for a new one.
    #[serde(default)]
    pub id: Option<PinId>,
    /// The draft the writer started from, when changing a pin.
    #[serde(default)]
    pub base: Option<PinDraft>,
    /// The pin as it should be.
    pub draft: PinDraft,
    /// Saves the first pin although the other devices are old builds.
    #[serde(default)]
    pub anyway: bool,
}

impl Call for PinSave {
    const NAME: &'static str = "pin.save";
    type Reply = PinId;
}

/// Removes a pin; its removal is kept for sync. `base` is the pin as the writer saw it.
///
/// Errors: `NotFound`, `Conflict` (the pin changed since `base`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinRemove {
    /// The pin to remove.
    pub id: PinId,
    /// The draft the writer saw.
    pub base: PinDraft,
}

impl Call for PinRemove {
    const NAME: &'static str = "pin.remove";
    type Reply = ();
}

/// Asks which maps show a page, with the pins that point at it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PinOnPage {
    /// The page.
    pub page: PageId,
}

impl Call for PinOnPage {
    const NAME: &'static str = "pin.on_page";
    type Reply = Vec<MapPins>;
}

/// The pins of one map that point at a page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapPins {
    /// The map.
    pub map: PageId,
    /// Its title.
    pub map_title: String,
    /// The pins pointing at the page.
    pub pins: Vec<PinRef>,
}

/// A pin that points at a page: its id, label and whether it is a conflict copy.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PinRef {
    /// The pin's id.
    pub id: PinId,
    /// Its label.
    pub label: String,
    /// Whether it is a copy kept from a conflict.
    pub conflict: bool,
}
