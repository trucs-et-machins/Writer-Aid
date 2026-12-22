//! Walks a JPEG's markers without decoding: the first frame, the scan count and the working set.

use super::super::Refusal;
use super::super::limits::{MAX_DECODED_BYTES, MAX_PROGRESSIVE_BYTES, MAX_SCANS};
use super::super::picture::area_bytes;

/// The first frame's size and component count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in super::super) struct Frame {
    /// Width in pixels.
    pub(in super::super) width: u32,
    /// Height in pixels.
    pub(in super::super) height: u32,
    /// Colour components: 1 (grey) or 3 (RGB).
    pub(in super::super) components: u8,
}

/// Walks every marker to the end of the picture and checks the frame and the scan count.
///
/// # Errors
///
/// Returns the [`Refusal`] for an unsupported JPEG, too many scans, a size over budget or damage.
pub(in super::super) fn inspect(bytes: &[u8]) -> Result<Frame, Refusal> {
    if bytes.get(..2) != Some(&[0xFF, 0xD8]) {
        return Err(Refusal::Unreadable);
    }
    let mut walk = Walk { bytes, at: 2 };
    let mut frame = None;
    let mut scans = 0_u32;
    loop {
        match walk.marker()? {
            0xD9 => break,
            0x00 => return Err(Refusal::Unreadable),
            0x01 | 0xD0..=0xD8 => {},
            0xDA => {
                if frame.is_none() {
                    return Err(Refusal::Unreadable);
                }
                walk.segment()?;
                walk.scan_data()?;
                scans += 1;
            },
            marker if is_frame(marker) => {
                if frame.is_some() {
                    return Err(Refusal::UnsupportedJpeg);
                }
                frame = Some(check_frame(marker, walk.segment()?)?);
            },
            _ => {
                walk.segment()?;
            },
        }
    }
    let frame = frame.ok_or(Refusal::Unreadable)?;
    if scans > MAX_SCANS {
        return Err(Refusal::TooManyScans);
    }
    Ok(frame)
}

/// Whether a marker starts a frame header (SOF), excluding DHT, JPG and DAC.
const fn is_frame(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC)
}

/// Checks a frame header: 8-bit, one or three components, and the sizes decoding would need.
fn check_frame(marker: u8, payload: &[u8]) -> Result<Frame, Refusal> {
    if !matches!(marker, 0xC0..=0xC2) {
        return Err(Refusal::UnsupportedJpeg);
    }
    let [
        precision,
        height_high,
        height_low,
        width_high,
        width_low,
        count,
    ] = <[u8; 6]>::try_from(payload.get(..6).ok_or(Refusal::Unreadable)?)
        .ok()
        .ok_or(Refusal::Unreadable)?;
    if precision != 8 {
        return Err(Refusal::UnsupportedJpeg);
    }
    let width = u32::from(u16::from_be_bytes([width_high, width_low]));
    let height = u32::from(u16::from_be_bytes([height_high, height_low]));
    if width == 0 || height == 0 {
        return Err(Refusal::Unreadable);
    }
    match count {
        1 | 3 => {},
        4 => return Err(Refusal::Cmyk),
        _ => return Err(Refusal::UnsupportedJpeg),
    }
    let factors = sampling(payload, count)?;
    check_sizes(marker == 0xC2, width, height, count, &factors)?;
    Ok(Frame {
        width,
        height,
        components: count,
    })
}

/// The horizontal and vertical sampling factors of each component, from the frame header.
fn sampling(payload: &[u8], count: u8) -> Result<Vec<(u64, u64)>, Refusal> {
    let specs = payload
        .get(6..6 + 3 * usize::from(count))
        .ok_or(Refusal::Unreadable)?;
    specs
        .as_chunks::<3>()
        .0
        .iter()
        .map(|&[_, packed, _]| {
            let (horizontal, vertical) = (packed >> 4, packed & 0x0F);
            if (1..=4).contains(&horizontal) && (1..=4).contains(&vertical) {
                Ok((u64::from(horizontal), u64::from(vertical)))
            } else {
                Err(Refusal::Unreadable)
            }
        })
        .collect()
}

/// Refuses a picture whose output, plus the 8-bit copy grey needs, or whose progressive
/// coefficients exceed the budgets.
fn check_sizes(
    progressive: bool,
    width: u32,
    height: u32,
    count: u8,
    factors: &[(u64, u64)],
) -> Result<(), Refusal> {
    let output = area_bytes(width, height, u64::from(count)).ok_or(Refusal::TooLargeDecoded)?;
    let copy = if count == 1 {
        area_bytes(width, height, 3).ok_or(Refusal::TooLargeDecoded)?
    } else {
        0
    };
    if output
        .checked_add(copy)
        .is_none_or(|total| total > MAX_DECODED_BYTES)
    {
        return Err(Refusal::TooLargeDecoded);
    }
    if progressive {
        let coefficients =
            coefficient_bytes(width, height, factors).ok_or(Refusal::TooLargeProgressive)?;
        if output
            .checked_add(coefficients)
            .is_none_or(|total| total > MAX_PROGRESSIVE_BYTES)
        {
            return Err(Refusal::TooLargeProgressive);
        }
    }
    Ok(())
}

/// Bytes of the 16-bit coefficient blocks a progressive decode keeps, counting whole MCUs.
fn coefficient_bytes(width: u32, height: u32, factors: &[(u64, u64)]) -> Option<u64> {
    let max_horizontal = factors.iter().map(|factor| factor.0).max()?;
    let max_vertical = factors.iter().map(|factor| factor.1).max()?;
    let mcus_x = u64::from(width).div_ceil(8 * max_horizontal);
    let mcus_y = u64::from(height).div_ceil(8 * max_vertical);
    factors
        .iter()
        .try_fold(0_u64, |total, &(horizontal, vertical)| {
            let blocks = mcus_x
                .checked_mul(horizontal)?
                .checked_mul(mcus_y)?
                .checked_mul(vertical)?;
            total.checked_add(blocks.checked_mul(64 * 2)?)
        })
}

/// A cursor over the marker stream. Every read is bounds-checked.
struct Walk<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Walk<'a> {
    /// The next byte, advancing the cursor.
    fn byte(&mut self) -> Result<u8, Refusal> {
        let byte = self
            .bytes
            .get(self.at)
            .copied()
            .ok_or(Refusal::Unreadable)?;
        self.at += 1;
        Ok(byte)
    }

    /// The next marker byte after `0xFF`, skipping fill bytes.
    fn marker(&mut self) -> Result<u8, Refusal> {
        if self.byte()? != 0xFF {
            return Err(Refusal::Unreadable);
        }
        let mut marker = self.byte()?;
        while marker == 0xFF {
            marker = self.byte()?;
        }
        Ok(marker)
    }

    /// The payload of a segment whose two-byte length follows the marker.
    fn segment(&mut self) -> Result<&'a [u8], Refusal> {
        let length = usize::from(u16::from_be_bytes([self.byte()?, self.byte()?]));
        let end = self
            .at
            .checked_add(length.checked_sub(2).ok_or(Refusal::Unreadable)?)
            .ok_or(Refusal::Unreadable)?;
        let payload = self.bytes.get(self.at..end).ok_or(Refusal::Unreadable)?;
        self.at = end;
        Ok(payload)
    }

    /// Skips entropy-coded data up to the next real marker (stuffed bytes and restarts are inside).
    fn scan_data(&mut self) -> Result<(), Refusal> {
        loop {
            let rest = self.bytes.get(self.at..).ok_or(Refusal::Unreadable)?;
            let found = rest
                .iter()
                .position(|&byte| byte == 0xFF)
                .ok_or(Refusal::Unreadable)?;
            self.at += found;
            match self.bytes.get(self.at + 1).copied() {
                Some(0x00 | 0xD0..=0xD7) => self.at += 2,
                Some(0xFF) => self.at += 1,
                Some(_) => return Ok(()),
                None => return Err(Refusal::Unreadable),
            }
        }
    }
}
