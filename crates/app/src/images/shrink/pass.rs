//! One resampling pass along one axis. The first pass premultiplies; the second un-premultiplies.

use super::super::{Channels, Refusal};
use super::kernel::Tap;

/// Horizontal pass over `rows` rows of `src_w` pixels: straight samples in, premultiplied out.
pub(super) fn horizontal(
    src: &[u8],
    src_w: usize,
    rows: usize,
    channels: Channels,
    taps: &[Tap],
) -> Result<Vec<u8>, Refusal> {
    let samples = channels.samples();
    let mut out = Vec::with_capacity(sized(taps.len(), rows, samples)?);
    for row in 0..rows {
        for tap in taps {
            let mut acc = [0.0_f64; 4];
            for (offset, &weight) in tap.weights.iter().enumerate() {
                let at = pixel_at(row, src_w, tap.first + offset, samples)?;
                let pixel = src.get(at..at + samples).ok_or(Refusal::Unreadable)?;
                for (slot, value) in acc.iter_mut().zip(premultiplied(pixel)) {
                    *slot = weight.mul_add(value, *slot);
                }
            }
            out.extend(acc.iter().take(samples).map(|&value| to_byte(value)));
        }
    }
    Ok(out)
}

/// Vertical pass over `taps.len()` output rows of `width` pixels: premultiplied in, straight out.
pub(super) fn vertical(
    src: &[u8],
    width: usize,
    rows: usize,
    channels: Channels,
    taps: &[Tap],
) -> Result<Vec<u8>, Refusal> {
    let samples = channels.samples();
    let mut out = Vec::with_capacity(sized(width, rows, samples)?);
    for tap in taps.iter().take(rows) {
        for column in 0..width {
            let mut acc = [0.0_f64; 4];
            for (offset, &weight) in tap.weights.iter().enumerate() {
                let at = pixel_at(tap.first + offset, width, column, samples)?;
                let pixel = src.get(at..at + samples).ok_or(Refusal::Unreadable)?;
                for (slot, &value) in acc.iter_mut().zip(pixel) {
                    *slot = weight.mul_add(f64::from(value), *slot);
                }
            }
            unpremultiplied(&acc, channels, &mut out);
        }
    }
    Ok(out)
}

/// Bytes of a pass output, checked.
fn sized(a: usize, b: usize, samples: usize) -> Result<usize, Refusal> {
    a.checked_mul(b)
        .and_then(|n| n.checked_mul(samples))
        .ok_or(Refusal::TooLargeDecoded)
}

/// Byte index of the pixel at (x, y), checked.
fn pixel_at(y: usize, width: usize, x: usize, samples: usize) -> Result<usize, Refusal> {
    y.checked_mul(width)
        .and_then(|row| row.checked_add(x))
        .and_then(|pixel| pixel.checked_mul(samples))
        .ok_or(Refusal::TooLargeDecoded)
}

/// A straight pixel as premultiplied values on the 0 to 255 scale; the fourth value is alpha.
fn premultiplied(pixel: &[u8]) -> [f64; 4] {
    match *pixel {
        [red, green, blue, alpha] => {
            let scale = f64::from(alpha) / 255.0;
            [
                f64::from(red) * scale,
                f64::from(green) * scale,
                f64::from(blue) * scale,
                f64::from(alpha),
            ]
        },
        [red, green, blue] => [f64::from(red), f64::from(green), f64::from(blue), 255.0],
        _ => [0.0; 4],
    }
}

/// Appends straight samples from premultiplied sums (fourth value alpha), rounded to bytes.
fn unpremultiplied(acc: &[f64; 4], channels: Channels, out: &mut Vec<u8>) {
    match channels {
        Channels::Rgb => out.extend(acc.iter().take(3).map(|&value| to_byte(value))),
        Channels::Rgba => {
            let alpha = acc[3];
            for &colour in acc.iter().take(3) {
                let straight = if alpha > 0.0 {
                    colour * 255.0 / alpha
                } else {
                    0.0
                };
                out.push(to_byte(straight));
            }
            out.push(to_byte(alpha));
        },
    }
}

/// Rounds to the nearest byte, clamped to 0 to 255.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and clamped to 0..=255 before the cast"
)]
const fn to_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
