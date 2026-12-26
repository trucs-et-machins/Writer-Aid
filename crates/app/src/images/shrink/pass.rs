//! One resampling pass along one axis. The first pass premultiplies; the second un-premultiplies.

use zeroize::Zeroizing;

use super::super::{Channels, Picture, Refusal};
use super::crew::Crew;
use super::kernel::Tap;

/// Horizontal pass over the rows of `picture`: straight samples in, premultiplied out. The
/// output is wiped on drop, also after an error.
pub(super) fn horizontal(
    picture: &Picture,
    taps: &[Tap],
    crew: Crew,
    told: &dyn Fn(usize),
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let samples = picture.channels().samples();
    let (src_w, rows) = picture.dims();
    let src = picture.pixels();
    let mut out = Zeroizing::new(vec![0; sized(taps.len(), rows, samples)?]);
    let work = |row: usize, line: &mut [u8]| {
        for (tap, filled) in taps.iter().zip(line.chunks_exact_mut(samples)) {
            let mut acc = [0.0_f64; 4];
            for (offset, &weight) in tap.weights.iter().enumerate() {
                let at = pixel_at(row, src_w, tap.first + offset, samples)?;
                let pixel = src.get(at..at + samples).ok_or(Refusal::Unreadable)?;
                for (slot, value) in acc.iter_mut().zip(premultiplied(pixel)) {
                    *slot = weight.mul_add(value, *slot);
                }
            }
            for (slot, &value) in filled.iter_mut().zip(&acc) {
                *slot = to_byte(value);
            }
        }
        Ok(())
    };
    crew.fill(&mut out, taps.len() * samples, &work, told)?;
    Ok(out)
}

/// Vertical pass, one output row of `width` pixels per tap: premultiplied in, straight out. The
/// output is wiped on drop, also after an error.
pub(super) fn vertical(
    middle: &Picture,
    taps: &[Tap],
    crew: Crew,
    told: &dyn Fn(usize),
) -> Result<Zeroizing<Vec<u8>>, Refusal> {
    let channels = middle.channels();
    let samples = channels.samples();
    let (width, _) = middle.dims();
    let src = middle.pixels();
    let mut out = Zeroizing::new(vec![0; sized(width, taps.len(), samples)?]);
    let work = |row: usize, line: &mut [u8]| {
        let tap = taps.get(row).ok_or(Refusal::Unreadable)?;
        for (column, filled) in line.chunks_exact_mut(samples).enumerate() {
            let mut acc = [0.0_f64; 4];
            for (offset, &weight) in tap.weights.iter().enumerate() {
                let at = pixel_at(tap.first + offset, width, column, samples)?;
                let pixel = src.get(at..at + samples).ok_or(Refusal::Unreadable)?;
                for (slot, &value) in acc.iter_mut().zip(pixel) {
                    *slot = weight.mul_add(f64::from(value), *slot);
                }
            }
            unpremultiplied(&acc, channels, filled);
        }
        Ok(())
    };
    crew.fill(&mut out, width * samples, &work, told)?;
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

/// Fills one pixel with straight samples from premultiplied sums (fourth value alpha).
fn unpremultiplied(acc: &[f64; 4], channels: Channels, pixel: &mut [u8]) {
    let [.., alpha] = *acc;
    let straight = |value: f64| match channels {
        Channels::Rgb => value,
        Channels::Rgba if alpha > 0.0 => value * 255.0 / alpha,
        Channels::Rgba => 0.0,
    };
    for (slot, &value) in pixel.iter_mut().zip(acc).take(3) {
        *slot = to_byte(straight(value));
    }
    if let Some(slot) = pixel.get_mut(3) {
        *slot = to_byte(alpha);
    }
}

/// Rounds to the nearest byte, clamped to 0 to 255.
#[expect(
    clippy::as_conversions,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and clamped to 0..=255 before the cast"
)]
pub(super) const fn to_byte(value: f64) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
