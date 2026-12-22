//! Lanczos3 weights for one axis. Windows are found in integers, so no float is turned into an
//! index; a tap outside the window has weight 0 anyway.

use std::f64::consts::PI;

/// The source samples one output sample is a weighted mean of.
pub(super) struct Tap {
    /// First source index of the window.
    pub(super) first: usize,
    /// Normalised weights, one per source index from `first`.
    pub(super) weights: Vec<f64>,
}

/// One tap per output index, mapping `src` source samples onto `dst` output samples.
pub(super) fn taps(src: u32, dst: u32) -> Vec<Tap> {
    (0..dst).map(|out| tap(src, dst, out)).collect()
}

fn tap(src: u32, dst: u32, out: u32) -> Tap {
    let scale = (f64::from(src) / f64::from(dst)).max(1.0);
    let centre = (f64::from(out) + 0.5) * f64::from(src) / f64::from(dst);
    let centre_units = (u64::from(out) * 2 + 1) * u64::from(src);
    let reach = 6 * u64::from(src.max(dst));
    let unit = 2 * u64::from(dst);
    let lo = centre_units.saturating_sub(reach) / unit;
    let hi = (centre_units + reach) / unit + 1;
    let lo = u32::try_from(lo.min(u64::from(src))).unwrap_or(src);
    let hi = u32::try_from(hi.min(u64::from(src))).unwrap_or(src);
    let mut weights: Vec<f64> = (lo..hi)
        .map(|index| lanczos((f64::from(index) + 0.5 - centre) / scale))
        .collect();
    let sum: f64 = weights.iter().sum();
    if sum.abs() > f64::EPSILON {
        for weight in &mut weights {
            *weight /= sum;
        }
    }
    Tap {
        first: usize::try_from(lo).unwrap_or(0),
        weights,
    }
}

/// The Lanczos3 kernel: sinc(x) · sinc(x / 3) for |x| < 3, else 0.
fn lanczos(x: f64) -> f64 {
    if x.abs() < f64::EPSILON {
        return 1.0;
    }
    if x.abs() >= 3.0 {
        return 0.0;
    }
    let px = PI * x;
    3.0 * px.sin() * (px / 3.0).sin() / (px * px)
}
