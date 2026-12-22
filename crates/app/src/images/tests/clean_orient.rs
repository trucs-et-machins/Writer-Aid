//! Orientation: the eight EXIF orientations on a non-square picture, checked against grid
//! operations written here from the orientation's meaning (never read from the implementation).

use super::super::clean::ingest;
use super::super::decode::decode;
use super::build::{png_chunk, png_with};
use super::clean_build::{Extras, jpeg_with_extras, png_with_chunks_at, tiff, webp_extended};
use super::clean_grid::{Cell, Grid};
use jpeg_encoder::ColorType as JpegColor;
use png::{BitDepth, ColorType as PngColor};

/// The picture as the eight orientations show it, from a stored `width` by `height` grid.
fn shown(orientation: u16, width: usize, height: usize) -> Grid {
    let stored = Grid::stored(width, height);
    match orientation {
        2 => stored.flip_h(),
        3 => stored.rot_180(),
        4 => stored.flip_v(),
        5 => stored.transpose(),
        6 => stored.rot_cw(),
        7 => stored.transpose().rot_180(),
        8 => stored.rot_ccw(),
        _ => stored,
    }
}

/// The (x, y) cells of a decoded picture, as a grid.
fn grid_of(bytes: &[u8]) -> Grid {
    let picture = decode(bytes).expect("the output is a picture the gate accepts");
    let (width, height) = picture.dims();
    let cells = picture
        .pixels()
        .chunks_exact(picture.channels().samples())
        .map(|pixel| match *pixel {
            [red, green, _] => (usize::from(red), usize::from(green)),
            _ => (0, 0),
        })
        .collect();
    Grid::from_cells(width, height, cells)
}

/// Asserts that the cleaned picture shows the stored grid in orientation `orientation`.
fn assert_shows(bytes: &[u8], orientation: u16, width: usize, height: usize) {
    let expected = shown(orientation, width, height);
    let actual = grid_of(bytes);
    assert_eq!(
        (actual.width(), actual.height()),
        (expected.width(), expected.height()),
        "orientation {orientation} swaps sides"
    );
    assert_eq!(actual, expected, "orientation {orientation}");
}

#[test]
fn eight_orientations_on_a_non_square_png_show_the_transformed_grid() {
    for orientation in 1..=8 {
        let png = png_with_chunks_at(5, 3, &[(b"eXIf", &tiff(Some(orientation), None))]);
        let clean = ingest(png).expect("accepted");
        assert_shows(&clean.bytes, orientation, 5, 3);
    }
}

#[test]
fn exif_prefix_in_a_png_block_is_accepted() {
    let block = [b"Exif\0\0".as_slice(), &tiff(Some(6), None)].concat();
    let clean = ingest(png_with_chunks_at(5, 3, &[(b"eXIf", &block)])).expect("accepted");
    assert_shows(&clean.bytes, 6, 5, 3);
}

#[test]
fn eight_orientations_on_a_webp_exif_chunk() {
    for orientation in 1..=8 {
        let webp = webp_extended(5, 3, None, Some(&tiff(Some(orientation), None)), None);
        let clean = ingest(webp).expect("accepted");
        assert_shows(&clean.bytes, orientation, 5, 3);
    }
}

#[test]
fn eight_orientations_on_a_jpeg_exif_block_swap_the_size() {
    for orientation in 1..=8 {
        let block = tiff(Some(orientation), None);
        let extras = Extras {
            exif: Some(&block),
            ..Extras::default()
        };
        let jpeg = jpeg_with_extras(32, 16, JpegColor::Rgb, &quadrants(32, 16), &extras);
        let clean = ingest(jpeg).expect("accepted");
        let (width, height) = if orientation >= 5 { (16, 32) } else { (32, 16) };
        assert_eq!((clean.width, clean.height), (width, height));
        let shown_corners = corners(&clean.bytes);
        let expected = shown(orientation, 2, 2);
        for (index, cell) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            let want = quadrant_colour(expected.at(cell.0, cell.1));
            let got = shown_corners.get(index).copied().unwrap_or_default();
            assert!(
                got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 16),
                "orientation {orientation} corner {index}: {got:?} vs {want:?}"
            );
        }
    }
}

#[test]
fn orientation_with_shrinking_moves_the_corners_as_the_grid_says() {
    for orientation in 1..=8 {
        let block = tiff(Some(orientation), None);
        let webp_or_png = png_quadrants(4100, 8, &block);
        let clean = ingest(webp_or_png).expect("accepted");
        let (width, height) = if orientation >= 5 {
            (8, 4096)
        } else {
            (4096, 8)
        };
        assert_eq!((clean.width, clean.height), (width, height));
        let expected = shown(orientation, 2, 2);
        let picked = corners(&clean.bytes);
        for (index, cell) in [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().enumerate() {
            let want = quadrant_colour(expected.at(cell.0, cell.1));
            let got = picked.get(index).copied().unwrap_or_default();
            assert!(
                got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3),
                "shrunk orientation {orientation} corner {index}: {got:?} vs {want:?}"
            );
        }
    }
}

#[test]
fn exif_orientation_one_or_absent_keeps_every_pixel() {
    let clean = ingest(png_with_chunks_at(5, 3, &[])).expect("accepted");
    assert_shows(&clean.bytes, 1, 5, 3);
    let plain = ingest(webp_extended(5, 3, None, None, None)).expect("accepted");
    assert_shows(&plain.bytes, 1, 5, 3);
}

#[test]
fn damaged_exif_blocks_read_as_orientation_one_and_never_fail() {
    let mut wrong_order = tiff(Some(6), None);
    wrong_order[0] = b'X';
    let mut wrong_magic = tiff(Some(6), None);
    wrong_magic[2] = 43;
    let mut past_end = tiff(Some(6), None);
    past_end[4..8].copy_from_slice(&0x7FFF_FFFF_u32.to_le_bytes());
    let mut huge_count = tiff(Some(6), None);
    huge_count[8..10].copy_from_slice(&0xFFFF_u16.to_le_bytes());
    let mut long_type = tiff(Some(6), None);
    long_type[12..14].copy_from_slice(&4_u16.to_le_bytes());
    let mut value_nine = tiff(Some(9), None);
    value_nine[18] = 9;
    let mut value_zero = tiff(Some(6), None);
    value_zero[18] = 0;
    let blocks: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"II".to_vec(),
        wrong_order,
        wrong_magic,
        past_end,
        huge_count,
        long_type,
        value_nine,
        value_zero,
        tiff(Some(6), None)[..14].to_vec(),
        tiff(
            None,
            Some("A very long name, but only the orientation counts"),
        )[..40]
            .to_vec(),
    ];
    for block in blocks {
        let clean = ingest(png_with_chunks_at(5, 3, &[(b"eXIf", &block)]))
            .expect("a damaged block is never a refusal");
        assert_shows(&clean.bytes, 1, 5, 3);
    }
}

#[test]
fn a_jpeg_with_a_garbage_exif_block_keeps_its_pixels() {
    let block = b"garbage that is not a TIFF block".to_vec();
    let extras = Extras {
        exif: Some(&block),
        ..Extras::default()
    };
    let jpeg = jpeg_with_extras(16, 8, JpegColor::Rgb, &quadrants(16, 8), &extras);
    let clean = ingest(jpeg).expect("accepted");
    assert_eq!((clean.width, clean.height), (16, 8));
}

/// The colour of a quadrant (x, y) of a 2 by 2 grid of quadrants.
pub(super) fn quadrant_colour(cell: Cell) -> [u8; 3] {
    match cell {
        (0, 0) => [200, 0, 0],
        (1, 0) => [0, 200, 0],
        (0, 1) => [0, 0, 200],
        _ => [200, 200, 200],
    }
}

/// RGB samples of a picture split into quadrants, each one colour from [`quadrant_colour`].
pub(super) fn quadrants(width: u32, height: u32) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let cell = (usize::from(x * 2 >= width), usize::from(y * 2 >= height));
            data.extend(quadrant_colour(cell));
        }
    }
    data
}

/// A PNG of the quadrant picture with an orientation block.
fn png_quadrants(width: u32, height: u32, block: &[u8]) -> Vec<u8> {
    let mut png = png_with(
        width,
        height,
        PngColor::Rgb,
        BitDepth::Eight,
        &quadrants(width, height),
    );
    let chunk = png_chunk(b"eXIf", block);
    png.splice(33..33, chunk);
    png
}

/// The colours of the four displayed corners: top-left, top-right, bottom-left, bottom-right.
fn corners(bytes: &[u8]) -> Vec<[u8; 3]> {
    let picture = decode(bytes).expect("a picture");
    let (width, height) = picture.dims();
    let at = |x: usize, y: usize| -> [u8; 3] {
        let start = (y * width + x) * 3;
        match picture.pixels().get(start..start + 3) {
            Some(&[red, green, blue]) => [red, green, blue],
            _ => [0; 3],
        }
    };
    vec![
        at(0, 0),
        at(width - 1, 0),
        at(0, height - 1),
        at(width - 1, height - 1),
    ]
}
