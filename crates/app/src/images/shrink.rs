//! Shrinking: a picture whose longest side is over 4096 pixels becomes 4096 on that side, with
//! Lanczos3 on premultiplied samples so transparent pixels never darken their neighbours.

mod kernel;
mod pass;

use zeroize::Zeroizing;

use super::limits::MAX_SIDE;
use super::{Picture, Refusal};

/// The size a picture of `width` by `height` is shrunk to for [`MAX_SIDE`].
#[cfg(test)]
pub(crate) fn target_dims(width: u32, height: u32) -> (u32, u32) {
    target_dims_within(width, height, MAX_SIDE)
}

/// The size shrunk so that the longest side is at most `max_side`. Pictures within it keep
/// their size; the other side is rounded to the nearest pixel and is never 0.
pub(crate) fn target_dims_within(width: u32, height: u32, max_side: u32) -> (u32, u32) {
    let long = width.max(height);
    if long <= max_side {
        return (width, height);
    }
    let short = width.min(height);
    let scaled = u64::from(short) * u64::from(max_side) + u64::from(long) / 2;
    let scaled = u32::try_from(scaled / u64::from(long))
        .unwrap_or(max_side)
        .max(1);
    if width >= height {
        (max_side, scaled)
    } else {
        (scaled, max_side)
    }
}

/// Shrinks `picture` to [`MAX_SIDE`] on its longest side; a picture within the limit is returned
/// unchanged.
///
/// # Errors
///
/// Returns [`Refusal::TooLargeDecoded`] or [`Refusal::Unreadable`] if the pass cannot be sized.
pub(crate) fn fit(picture: Picture) -> Result<Picture, Refusal> {
    fit_within(picture, MAX_SIDE)
}

/// Shrinks `picture` so its longest side is at most `max_side`; within it, unchanged.
///
/// # Errors
///
/// Returns [`Refusal::TooLargeDecoded`] or [`Refusal::Unreadable`] if the pass cannot be sized.
pub(crate) fn fit_within(picture: Picture, max_side: u32) -> Result<Picture, Refusal> {
    let (width, height) = (picture.width(), picture.height());
    let (out_w, out_h) = target_dims_within(width, height, max_side);
    if (out_w, out_h) == (width, height) {
        return Ok(picture);
    }
    let channels = picture.channels();
    let (src_w, src_h) = picture.dims();
    let (dst_w, dst_h) = (usize::try_from(out_w), usize::try_from(out_h));
    let (Ok(dst_w), Ok(dst_h)) = (dst_w, dst_h) else {
        return Err(Refusal::TooLargeDecoded);
    };
    let across = kernel::taps(width, out_w);
    let down = kernel::taps(height, out_h);
    let middle = Zeroizing::new(pass::horizontal(
        picture.pixels(),
        src_w,
        src_h,
        channels,
        &across,
    )?);
    drop(picture);
    let out = pass::vertical(&middle, dst_w, dst_h, channels, &down)?;
    Ok(Picture::new(out_w, out_h, channels, out))
}
