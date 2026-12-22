//! What the app knows of each picture on this device: its state and size. The bytes stay in the
//! app (ADR 0027); a picture the app does not list is not here yet.

use std::collections::BTreeMap;

use wa_api::PictureState;
use wa_domain::ImageId;

/// A picture's state and size in pixels, as the app reads them; 0 while unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PictureFact {
    /// Where the picture stands on this device.
    pub state: PictureState,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
}

/// The pictures of the open vault, by id.
pub(crate) type Pictures = BTreeMap<ImageId, PictureFact>;
