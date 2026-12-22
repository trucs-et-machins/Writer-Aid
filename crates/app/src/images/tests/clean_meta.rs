//! Hidden data: GPS-like text, names, comments, XMP and text chunks never reach the output bytes.

use super::super::clean::ingest;
use super::super::decode::decode;
use super::clean_build::{
    Extras, jpeg_markers, jpeg_with_extras, png_kinds, png_with_chunks_at, tiff, webp_extended,
};
use jpeg_encoder::ColorType as JpegColor;

const SECRET: &[u8] = b"SECRET";

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

#[test]
fn jpeg_exif_xmp_and_comments_are_absent_from_the_output() {
    let block = tiff(Some(6), Some("SECRETMAKE"));
    let xmp = b"<x:xmpmeta>SECRETXMP</x:xmpmeta>";
    let extras = Extras {
        exif: Some(&block),
        xmp: Some(xmp),
        comment: Some(b"SECRETCOMMENT"),
        ..Extras::default()
    };
    let input = jpeg_with_extras(32, 16, JpegColor::Rgb, &[90; 32 * 16 * 3], &extras);
    assert!(
        contains(&input, SECRET),
        "the input really carries the secrets"
    );
    let clean = ingest(input).expect("accepted");
    assert!(!contains(&clean.bytes, SECRET));
    let markers = jpeg_markers(&clean.bytes);
    assert!(
        markers
            .iter()
            .all(|marker| !matches!(marker, 0xE1 | 0xE2 | 0xED | 0xFE)),
        "markers {markers:02X?}"
    );
    assert_eq!(
        (clean.width, clean.height),
        (16, 32),
        "orientation 6 still applies"
    );
}

#[test]
fn png_exif_and_text_chunks_are_absent_from_the_output() {
    let block = tiff(Some(3), Some("SECRETMAKE"));
    let input = png_with_chunks_at(
        16,
        16,
        &[
            (b"eXIf", &block),
            (b"tEXt", b"Comment\0SECRETTEXT"),
            (b"zTXt", b"Comment\0\0SECRETZTXT"),
            (b"iTXt", b"Comment\0\0\0\0\0SECRETITXT"),
            (b"tIME", &[7, 230, 12, 22, 10, 0, 0]),
        ],
    );
    assert!(contains(&input, SECRET));
    let clean = ingest(input).expect("accepted");
    assert!(!contains(&clean.bytes, SECRET));
    let kinds = png_kinds(&clean.bytes);
    assert!(
        kinds
            .iter()
            .all(|kind| matches!(kind, b"IHDR" | b"IDAT" | b"IEND")),
        "chunks {kinds:?}"
    );
}

#[test]
fn webp_exif_and_xmp_are_absent_from_the_output() {
    let block = tiff(None, Some("SECRETMAKE"));
    let input = webp_extended(16, 16, None, Some(&block), Some(b"<x:xmpmeta>SECRETXMP"));
    assert!(contains(&input, SECRET));
    let clean = ingest(input).expect("accepted");
    assert!(!contains(&clean.bytes, SECRET));
    assert_eq!(png_kinds(&clean.bytes).first(), Some(b"IHDR"));
}

#[test]
fn a_grey_jpeg_with_a_grey_profile_comes_out_rgb_without_a_profile() {
    let profile = super::clean_build::gray_or_rgb_profile(3000, *b"GRAY");
    let extras = Extras {
        icc: Some(&profile),
        ..Extras::default()
    };
    let input = jpeg_with_extras(16, 16, JpegColor::Luma, &[128; 256], &extras);
    let clean = ingest(input).expect("accepted");
    let picture = decode(&clean.bytes).expect("the output reads back");
    assert_eq!(picture.channels(), super::super::Channels::Rgb);
    assert!(
        !jpeg_markers(&clean.bytes).contains(&0xE2),
        "no profile is written"
    );
}
