//! Compressed metadata, decoded-size expansion and malformed headers, all made in memory.

use std::io::Cursor;

use super::super::Refusal;
use super::super::decode::decode;
use super::build::*;
use super::deflate::zlib_zeros;

/// A 1x1 PNG whose iCCP profile inflates to about 180 MB, above the 160 MiB limit.
fn iccp_bomb() -> Vec<u8> {
    let mut body = b"p\0\0".to_vec();
    body.extend(zlib_zeros(700_000));
    png_with_chunk(b"iCCP", &body)
}

/// A 1x1 PNG whose iCCP profile inflates to about 15 MB, under the limit, so only the skip
/// (not the limit) keeps it unread.
fn iccp_within_budget() -> Vec<u8> {
    let mut body = b"p\0\0".to_vec();
    body.extend(zlib_zeros(60_000));
    png_with_chunk(b"iCCP", &body)
}

#[test]
fn a_profile_within_the_budget_is_still_not_read() {
    let bytes = iccp_within_budget();
    let reader = super::super::png::open(&bytes).expect("header");
    assert!(reader.info().icc_profile.is_none());
}

#[test]
fn compressed_profile_is_never_inflated_at_decode() {
    let bytes = iccp_bomb();
    let reader = super::super::png::open(&bytes).expect("header");
    assert!(reader.info().icc_profile.is_none());
}

#[test]
fn the_profile_bomb_inflates_when_read_without_the_gate() {
    let bytes = iccp_bomb();
    let unlimited = png::Limits { bytes: usize::MAX };
    let uncapped = png::Decoder::new_with_limits(Cursor::new(bytes.as_slice()), unlimited)
        .read_info()
        .expect("header");
    assert!(uncapped.info().icc_profile.is_some());
}

#[test]
fn iccp_bomb_still_decodes_to_its_picture() {
    let picture = decode(&iccp_bomb()).expect("the profile is dropped, the picture is kept");
    assert_eq!((picture.width(), picture.height()), (1, 1));
}

#[test]
fn compressed_text_bombs_are_not_inflated_at_decode() {
    let zlib = zlib_zeros(700_000);
    let mut ztxt = b"p\0\0".to_vec();
    ztxt.extend(&zlib);
    let mut itxt = b"p\0\x01\0\0\0".to_vec();
    itxt.extend(&zlib);
    for (kind, body) in [(&b"zTXt"[..], ztxt), (&b"iTXt"[..], itxt)] {
        let picture = decode(&png_with_chunk(kind, &body)).expect("text is not decoded");
        assert_eq!((picture.width(), picture.height()), (1, 1));
    }
}

#[test]
fn grey_expanded_to_rgb_counts_the_copy() {
    assert_eq!(
        decode(&png_header_as(12_000, 12_000, 8, 0)),
        Err(Refusal::TooLargeDecoded)
    );
    assert_eq!(
        decode(&png_header_as(8_192, 8_192, 8, 0)),
        Err(Refusal::TooLargeDecoded)
    );
    assert_ne!(
        decode(&png_header_as(8_192, 4_608, 8, 0)),
        Err(Refusal::TooLargeDecoded)
    );
}

#[test]
fn sixteen_bit_grey_at_8192_by_4608_is_refused() {
    assert_eq!(
        decode(&png_header_as(8_192, 4_608, 16, 0)),
        Err(Refusal::TooLargeDecoded)
    );
}

#[test]
fn huge_declared_idat_is_unreadable_not_a_panic() {
    let mut bytes = png_ihdr(4, 4, 8, 6);
    bytes.extend([0x7F, 0xFF, 0xFF, 0xFF]);
    bytes.extend(b"IDAT");
    bytes.extend([0; 8]);
    assert_eq!(decode(&bytes), Err(Refusal::Unreadable));
}

#[test]
fn huge_declared_webp_chunk_is_an_error_not_an_allocation() {
    let still = webp_lossless(4, 4);
    let mut bytes = still[..12].to_vec();
    bytes.extend(b"ABCD");
    bytes.extend(0x7FFF_FFF0_u32.to_le_bytes());
    bytes.extend(&still[12..]);
    let size = u32::try_from(bytes.len() - 8).expect("small");
    bytes[4..8].copy_from_slice(&size.to_le_bytes());
    let refusal = decode(&bytes).err();
    assert!(refusal.is_some());
}
