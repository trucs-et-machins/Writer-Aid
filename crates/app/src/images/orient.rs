//! EXIF orientation: the eight orientations and how each maps stored pixels to the shown picture.

mod tiff;

use super::{Picture, Refusal};

/// An EXIF orientation, 1 (as stored) to 8. Anything unusual reads as 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Orientation(u8);

impl Orientation {
    /// The orientation a TIFF block (the EXIF payload) asks for.
    pub(crate) fn from_tiff(tiff: &[u8]) -> Self {
        Self(tiff::read_orientation(tiff))
    }

    /// The orientation a picture without any EXIF block has: as stored.
    pub(crate) const fn stored() -> Self {
        Self(1)
    }

    /// Whether the orientation turns the picture a quarter turn, so width and height swap.
    pub(crate) const fn swaps_sides(self) -> bool {
        self.0 >= 5
    }

    /// The picture as shown: pixels moved so that the stored corner named by the table ends up
    /// at the displayed corner. Orientation 1 returns the picture unchanged.
    ///
    /// # Errors
    ///
    /// Returns [`Refusal::TooLargeDecoded`] when the new size overflows.
    pub(crate) fn apply(self, picture: Picture) -> Result<Picture, Refusal> {
        if self.0 == 1 {
            return Ok(picture);
        }
        let (width, height) = picture.dims();
        let (out_w, out_h) = if self.swaps_sides() {
            (height, width)
        } else {
            (width, height)
        };
        let samples = picture.channels().samples();
        let mut out = Vec::new();
        out.try_reserve_exact(
            out_w
                .checked_mul(out_h)
                .and_then(|n| n.checked_mul(samples))
                .ok_or(Refusal::TooLargeDecoded)?,
        )
        .ok()
        .ok_or(Refusal::TooLargeDecoded)?;
        for dy in 0..out_h {
            for dx in 0..out_w {
                let (sx, sy) = self.stored_of(width, height, dx, dy);
                let at = sy
                    .checked_mul(width)
                    .and_then(|row| row.checked_add(sx))
                    .and_then(|pixel| pixel.checked_mul(samples))
                    .ok_or(Refusal::TooLargeDecoded)?;
                let pixel = picture
                    .pixels()
                    .get(at..at.checked_add(samples).ok_or(Refusal::Unreadable)?)
                    .ok_or(Refusal::Unreadable)?;
                out.extend_from_slice(pixel);
            }
        }
        let new_w = u32::try_from(out_w).ok().ok_or(Refusal::TooLargeDecoded)?;
        let new_h = u32::try_from(out_h).ok().ok_or(Refusal::TooLargeDecoded)?;
        Ok(Picture::new(new_w, new_h, picture.channels(), out))
    }

    /// The stored pixel (x, y) that shows at displayed position (dx, dy), for a stored picture of
    /// `width` by `height`. Each table row is the EXIF specification's orientation.
    const fn stored_of(self, width: usize, height: usize, dx: usize, dy: usize) -> (usize, usize) {
        let right = width.saturating_sub(1);
        let bottom = height.saturating_sub(1);
        match self.0 {
            2 => (right.saturating_sub(dx), dy),
            3 => (right.saturating_sub(dx), bottom.saturating_sub(dy)),
            4 => (dx, bottom.saturating_sub(dy)),
            5 => (dy, dx),
            6 => (dy, bottom.saturating_sub(dx)),
            7 => (right.saturating_sub(dy), bottom.saturating_sub(dx)),
            8 => (right.saturating_sub(dy), dx),
            _ => (dx, dy),
        }
    }
}
