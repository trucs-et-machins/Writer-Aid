//! Alpha: a picture whose alpha is 255 everywhere is opaque, and its alpha channel is dropped.

use super::super::{Channels, Picture};

/// The picture with its alpha channel removed when every alpha value is 255; otherwise as given.
pub(super) fn drop_opaque(picture: Picture) -> Picture {
    if picture.channels() == Channels::Rgb {
        return picture;
    }
    let pixels = picture.pixels().as_chunks::<4>().0;
    if !pixels.iter().all(|&[_, _, _, alpha]| alpha == 255) {
        return picture;
    }
    let rgb: Vec<u8> = pixels
        .iter()
        .flat_map(|&[red, green, blue, _]| [red, green, blue])
        .collect();
    Picture::new(picture.width(), picture.height(), Channels::Rgb, rgb)
}
