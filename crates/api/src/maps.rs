//! Map calls (ADR 0029). A map is a page of kind `map`, with or without a picture; the calls
//! carry the picture's state, never its bytes (those are answered by the picture calls).

use serde::{Deserialize, Serialize};
use wa_domain::PageId;

use crate::pins::PinView;
use crate::{Call, ImageId};

/// Where a picture stands on this device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PictureState {
    /// The picture is here and opens.
    Here,
    /// Its record or bytes are not here yet; sync brings them.
    NotYet,
    /// The writer removed it.
    Removed,
    /// The bytes are here but do not open.
    Damaged,
}

/// The picture of a map: its id, state and size in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapPicture {
    /// The picture's id.
    pub id: ImageId,
    /// Where the picture stands on this device.
    pub state: PictureState,
    /// Width in pixels; 0 while unknown.
    pub width: u32,
    /// Height in pixels; 0 while unknown.
    pub height: u32,
}

/// One line of the map list.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapSummary {
    /// The map page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// The picture's state; absent when the map has no picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<PictureState>,
    /// How many pins the map holds.
    pub pins: u32,
    /// How many of those pins are copies kept from a conflict.
    #[serde(default)]
    pub conflicts: u32,
}

/// A map with its picture and pins.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MapView {
    /// The map page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// The picture; absent when the map has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<MapPicture>,
    /// The pins of the map.
    pub pins: Vec<PinView>,
}

/// Asks for the maps, by title. A unit call: it encodes as `null`, as `inbox.list` does.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapList;

impl Call for MapList {
    const NAME: &'static str = "map.list";
    type Reply = Vec<MapSummary>;
}

/// Asks for one map.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapGet {
    /// The map page.
    pub id: PageId,
}

impl Call for MapGet {
    const NAME: &'static str = "map.get";
    type Reply = MapView;
}

/// Sets the picture of a map. `base` is the picture the writer saw (none when it had none).
///
/// Errors: `NotFound`, `Conflict` (the picture changed since `base`), `PictureNotHere`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSetImage {
    /// The map page.
    pub id: PageId,
    /// The picture the writer saw, or none.
    pub base: Option<ImageId>,
    /// The picture to show.
    pub image: ImageId,
}

impl Call for MapSetImage {
    const NAME: &'static str = "map.set_image";
    type Reply = ();
}

/// Takes the picture off a map. Its pins stay. `base` is the picture the writer saw.
///
/// Errors: `NotFound`, `Conflict`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapRemoveImage {
    /// The map page.
    pub id: PageId,
    /// The picture the writer saw, or none.
    pub base: Option<ImageId>,
}

impl Call for MapRemoveImage {
    const NAME: &'static str = "map.remove_image";
    type Reply = ();
}
