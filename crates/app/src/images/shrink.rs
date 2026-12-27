//! Shrinking: a picture whose longest side is over 4096 pixels becomes 4096 on that side, with
//! Lanczos3 on premultiplied samples so transparent pixels never darken their neighbours.

mod crew;
mod kernel;
mod pass;
#[cfg(test)]
mod tests;

use self::crew::Crew;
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
/// unchanged. `told` hears the rows done and the rows in all, on this thread.
///
/// # Errors
///
/// Returns [`Refusal::TooLargeDecoded`] or [`Refusal::Unreadable`] if the pass cannot be sized.
pub(crate) fn fit(picture: Picture, told: &dyn Fn(usize, usize)) -> Result<Picture, Refusal> {
    fit_within(picture, MAX_SIDE, told)
}

/// Shrinks `picture` so its longest side is at most `max_side`; within it, unchanged. `told` as
/// in [`fit`]. A large picture is shrunk by several threads.
///
/// # Errors
///
/// Returns [`Refusal::TooLargeDecoded`] or [`Refusal::Unreadable`] if the pass cannot be sized.
pub(crate) fn fit_within(
    picture: Picture,
    max_side: u32,
    told: &dyn Fn(usize, usize),
) -> Result<Picture, Refusal> {
    let crew = Crew::for_source(picture.pixels().len());
    fit_with(picture, max_side, crew, told)
}

/// [`fit_within`] with the threads given; the bytes are the same for any number of them.
fn fit_with(
    picture: Picture,
    max_side: u32,
    crew: Crew,
    told: &dyn Fn(usize, usize),
) -> Result<Picture, Refusal> {
    let (width, height) = (picture.width(), picture.height());
    let (out_w, out_h) = target_dims_within(width, height, max_side);
    if (out_w, out_h) == (width, height) {
        return Ok(picture);
    }
    let channels = picture.channels();
    let (_, src_h) = picture.dims();
    let across = kernel::taps(width, out_w);
    let down = kernel::taps(height, out_h);
    let rows = src_h.saturating_add(down.len());
    let mut middle = pass::horizontal(&picture, &across, crew, &|done| told(done, rows))?;
    drop(picture);
    let middle = Picture::new(out_w, height, channels, std::mem::take(&mut *middle));
    let mut out = pass::vertical(&middle, &down, crew, &|done| {
        told(src_h.saturating_add(done), rows);
    })?;
    Ok(Picture::new(
        out_w,
        out_h,
        channels,
        std::mem::take(&mut *out),
    ))
}
