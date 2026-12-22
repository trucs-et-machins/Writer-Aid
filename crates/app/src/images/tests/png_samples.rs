//! Sample values, packing and expected 8-bit results for the PNG matrix; the expected values come
//! from the source sample, never from the decoder.

use png::{BitDepth, ColorType as PngColor};

/// The source sample of channel `c` at (x, y), spread over the whole range of `bits`.
pub(super) fn sample(x: u32, y: u32, c: u32, bits: u8) -> u32 {
    (x * 1031 + y * 4099 + c * 7919 + 17) % (1 << bits)
}

/// Channels stored per pixel for a colour type (palettes store one index).
pub(super) const fn stored_channels(color: PngColor) -> u32 {
    match color {
        PngColor::Grayscale | PngColor::Indexed => 1,
        PngColor::GrayscaleAlpha => 2,
        PngColor::Rgb => 3,
        PngColor::Rgba => 4,
    }
}

pub(super) const fn depth_of(bits: u8) -> BitDepth {
    match bits {
        1 => BitDepth::One,
        2 => BitDepth::Two,
        4 => BitDepth::Four,
        8 => BitDepth::Eight,
        _ => BitDepth::Sixteen,
    }
}

/// The 8-bit value a sample must decode to: `sample / 257` rounded for 16 bits, scaled for
/// lower depths, unchanged at 8 bits.
pub(super) fn to_eight(value: u32, bits: u8) -> u8 {
    let scaled = match bits {
        16 => (2 * value + 257) / 514,
        8 => value,
        _ => value * 255 / ((1 << bits) - 1),
    };
    u8::try_from(scaled).expect("8-bit value")
}

/// Packs one row of samples as PNG stores them: big-endian at 16 bits, MSB first below 8.
pub(super) fn pack_row(row: &[u32], bits: u8) -> Vec<u8> {
    match bits {
        16 => row
            .iter()
            .flat_map(|value| u16::try_from(*value).expect("16-bit").to_be_bytes())
            .collect(),
        8 => row
            .iter()
            .map(|value| u8::try_from(*value).expect("8-bit"))
            .collect(),
        _ => {
            let per_byte = usize::from(8 / bits);
            row.chunks(per_byte)
                .map(|chunk| {
                    chunk.iter().enumerate().fold(0_u8, |byte, (index, value)| {
                        let shift = 8 - bits * u8::try_from(index + 1).expect("few per byte");
                        byte | (u8::try_from(*value).expect("below 8 bits") << shift)
                    })
                })
                .collect()
        },
    }
}

/// The palette of a `bits`-deep indexed case: entry `i` is an RGB colour.
pub(super) fn palette(bits: u8) -> Vec<u8> {
    (0..1_u32 << bits)
        .flat_map(|index| {
            [
                (index * 37) % 256,
                (index * 91) % 256,
                (index * 13 + 5) % 256,
            ]
        })
        .map(|value| u8::try_from(value).expect("byte"))
        .collect()
}

/// The tRNS alpha of each palette entry.
pub(super) fn palette_alpha(bits: u8) -> Vec<u8> {
    (0..1_u32 << bits)
        .map(|index| u8::try_from((index * 53 + 9) % 256).expect("byte"))
        .collect()
}

/// The tRNS value of a grey or RGB case: the sample value that becomes transparent.
pub(super) fn transparent_value(bits: u8) -> u32 {
    1 % (1 << bits)
}
