//! Every PNG colour type and bit depth, with and without transparency, checked against the
//! values the source pixels were built from (never against the decoder).

use std::borrow::Cow;

use png::{ColorType as PngColor, Info};

use super::super::Channels;
use super::super::decode::decode;
use super::build::png_info;
use super::png_samples::{
    depth_of, pack_row, palette, palette_alpha, sample, stored_channels, to_eight,
    transparent_value,
};

const WIDTH: u32 = 5;
const HEIGHT: u32 = 3;

/// One PNG to write: colour type, bit depth in bits, and whether a tRNS chunk is present.
struct Case {
    color: PngColor,
    bits: u8,
    trns: bool,
}

/// The tRNS chunk body for a case, as PNG stores it.
fn trns_chunk(case: &Case) -> Vec<u8> {
    match case.color {
        PngColor::Grayscale => pack_row(&[transparent_value(case.bits)], 16),
        PngColor::Rgb => pack_row(&[transparent_value(case.bits); 3], 16),
        PngColor::Indexed => palette_alpha(case.bits),
        PngColor::GrayscaleAlpha | PngColor::Rgba => Vec::new(),
    }
}

/// The value of every stored sample, row by row.
fn rows(case: &Case) -> Vec<Vec<u32>> {
    let channels = stored_channels(case.color);
    (0..HEIGHT)
        .map(|y| {
            (0..WIDTH)
                .flat_map(|x| (0..channels).map(move |c| sample(x, y, c, case.bits)))
                .collect()
        })
        .collect()
}

/// The PNG bytes of a case: its header information and its packed samples.
fn encode(case: &Case) -> Vec<u8> {
    let mut info = Info::with_size(WIDTH, HEIGHT);
    info.color_type = case.color;
    info.bit_depth = depth_of(case.bits);
    if case.color == PngColor::Indexed {
        info.palette = Some(Cow::Owned(palette(case.bits)));
    }
    if case.trns {
        info.trns = Some(Cow::Owned(trns_chunk(case)));
    }
    let data: Vec<u8> = rows(case)
        .iter()
        .flat_map(|row| pack_row(row, case.bits))
        .collect();
    png_info(info, &data)
}

/// The 8-bit pixels a case must decode to, and whether they carry alpha.
fn expected(case: &Case) -> (Channels, Vec<u8>) {
    let mut out = Vec::new();
    let alpha = case.trns || matches!(case.color, PngColor::GrayscaleAlpha | PngColor::Rgba);
    let channels = Channels::from_alpha(alpha);
    for row in rows(case) {
        for pixel in row.chunks(usize::try_from(stored_channels(case.color)).expect("small")) {
            out.extend(expected_pixel(case, pixel));
        }
    }
    (channels, out)
}

/// One pixel of the expected output, from its stored sample values.
fn expected_pixel(case: &Case, pixel: &[u32]) -> Vec<u8> {
    let bits = case.bits;
    let eight = |value: u32| to_eight(value, bits);
    let transparent = |on: bool| -> u8 { if case.trns && on { 0 } else { 255 } };
    match (case.color, pixel) {
        (PngColor::Grayscale, [grey]) => {
            let value = eight(*grey);
            let mut out = vec![value; 3];
            if case.trns {
                out.push(transparent(*grey == transparent_value(bits)));
            }
            out
        },
        (PngColor::GrayscaleAlpha, [grey, alpha]) => {
            let value = eight(*grey);
            vec![value, value, value, eight(*alpha)]
        },
        (PngColor::Rgb, [red, green, blue]) => {
            let is_clear = [*red, *green, *blue] == [transparent_value(bits); 3];
            let mut out = vec![eight(*red), eight(*green), eight(*blue)];
            if case.trns {
                out.push(transparent(is_clear));
            }
            out
        },
        (PngColor::Rgba, [red, green, blue, alpha]) => {
            vec![eight(*red), eight(*green), eight(*blue), eight(*alpha)]
        },
        (PngColor::Indexed, [index]) => {
            let slot = usize::try_from(*index).expect("small");
            let colours = palette(bits);
            let mut out = colours
                .get(slot * 3..slot * 3 + 3)
                .expect("palette entry")
                .to_vec();
            if case.trns {
                out.push(palette_alpha(bits).get(slot).copied().expect("alpha"));
            }
            out
        },
        _ => panic!("a pixel has the sample count of its colour type"),
    }
}

fn cases() -> Vec<Case> {
    let mut all = Vec::new();
    for bits in [1, 2, 4, 8, 16] {
        for trns in [false, true] {
            all.push(Case {
                color: PngColor::Grayscale,
                bits,
                trns,
            });
        }
    }
    for bits in [8, 16] {
        for trns in [false, true] {
            all.push(Case {
                color: PngColor::Rgb,
                bits,
                trns,
            });
        }
        all.push(Case {
            color: PngColor::GrayscaleAlpha,
            bits,
            trns: false,
        });
        all.push(Case {
            color: PngColor::Rgba,
            bits,
            trns: false,
        });
    }
    for bits in [1, 2, 4, 8] {
        for trns in [false, true] {
            all.push(Case {
                color: PngColor::Indexed,
                bits,
                trns,
            });
        }
    }
    all
}

#[test]
fn every_colour_type_and_depth_decodes_to_the_source_values() {
    for case in cases() {
        let bytes = encode(&case);
        let picture = decode(&bytes).expect("accepted");
        let (channels, pixels) = expected(&case);
        let label = format!("{:?} {} bits trns {}", case.color, case.bits, case.trns);
        assert_eq!(picture.channels(), channels, "{label}");
        assert_eq!(picture.pixels(), pixels.as_slice(), "{label}");
    }
}

#[test]
fn text_chunks_are_skipped_unread() {
    let mut ztxt = b"Title\0\0".to_vec();
    ztxt.extend(super::deflate::zlib_zeros(1));
    let bytes = super::build::png_with_chunks(&[
        (b"tEXt", b"Title\0hello"),
        (b"zTXt", &ztxt),
        (b"iTXt", b"Title\0\0\0\0\0hello"),
    ]);
    let reader = super::super::png::open(&bytes).expect("header");
    let info = reader.info();
    assert_eq!(info.uncompressed_latin1_text.len(), 0);
    assert_eq!(info.compressed_latin1_text.len(), 0);
    assert_eq!(info.utf8_text.len(), 0);
}
