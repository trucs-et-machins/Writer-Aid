//! Builders for the cleaning tests: pictures whose pixels are known, with metadata injected.

use jpeg_encoder::{ColorType as JpegColor, Encoder as JpegEncoder};
use png::{BitDepth, ColorType as PngColor};

use super::build::{png_chunk, png_with, riff_chunk};

/// Extra segments written into a JPEG.
#[derive(Default)]
pub(super) struct Extras<'a> {
    /// ICC profile, as APP2 segments.
    pub(super) icc: Option<&'a [u8]>,
    /// EXIF TIFF block, as an APP1 segment with the `Exif` prefix.
    pub(super) exif: Option<&'a [u8]>,
    /// XMP packet, as an APP1 segment with the XMP namespace.
    pub(super) xmp: Option<&'a [u8]>,
    /// Comment, as a COM segment right after the start of image.
    pub(super) comment: Option<&'a [u8]>,
}

/// RGB bytes whose pixel (x, y) is (x, y, 0): the picture's own coordinates, for orientation.
pub(super) fn coordinates(width: u32, height: u32) -> Vec<u8> {
    let mut data = Vec::new();
    for y in 0..height {
        for x in 0..width {
            data.extend([byte(x), byte(y), 0]);
        }
    }
    data
}

fn byte(value: u32) -> u8 {
    u8::try_from(value % 256).unwrap_or(0)
}

/// A coordinate PNG with the given chunks placed right after IHDR.
pub(super) fn png_with_chunks_at(width: u32, height: u32, chunks: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut png = png_with(
        width,
        height,
        PngColor::Rgb,
        BitDepth::Eight,
        &coordinates(width, height),
    );
    let body: Vec<u8> = chunks
        .iter()
        .flat_map(|(kind, data)| png_chunk(kind, data))
        .collect();
    png.splice(33..33, body);
    png
}

/// A TIFF block (little-endian) with an orientation entry and/or a Make entry.
pub(super) fn tiff(orientation: Option<u16>, make: Option<&str>) -> Vec<u8> {
    let count = u16::from(orientation.is_some()) + u16::from(make.is_some());
    let mut entries = Vec::new();
    let mut data = Vec::new();
    let data_start = 8 + 2 + 12 * u32::from(count) + 4;
    if let Some(value) = orientation {
        let [low, high] = value.to_le_bytes();
        entries.push((0x0112_u16, 3_u16, 1_u32, [low, high, 0, 0]));
    }
    if let Some(text) = make {
        let mut bytes = text.as_bytes().to_vec();
        bytes.push(0);
        let offset = data_start + u32::try_from(data.len()).unwrap_or(0);
        let len = u32::try_from(bytes.len()).unwrap_or(0);
        entries.push((0x010F, 2, len, offset.to_le_bytes()));
        data.extend(bytes);
    }
    let mut out = b"II".to_vec();
    out.extend(42_u16.to_le_bytes());
    out.extend(8_u32.to_le_bytes());
    out.extend(count.to_le_bytes());
    for (tag, kind, n, value) in entries {
        out.extend(tag.to_le_bytes());
        out.extend(kind.to_le_bytes());
        out.extend(n.to_le_bytes());
        out.extend(value);
    }
    out.extend(0_u32.to_le_bytes());
    out.extend(data);
    out
}

/// A JPEG of `data` (samples of `color`) with the given extra segments, at quality 90.
pub(super) fn jpeg_with_extras(
    width: u32,
    height: u32,
    color: JpegColor,
    data: &[u8],
    extras: &Extras<'_>,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new(&mut out, 90);
    if let Some(profile) = extras.icc {
        encoder.add_icc_profile(profile).expect("profile fits");
    }
    if let Some(block) = extras.exif {
        encoder.add_exif_metadata(block).expect("block fits");
    }
    if let Some(packet) = extras.xmp {
        let body = [b"http://ns.adobe.com/xap/1.0/\0".as_slice(), packet].concat();
        encoder.add_app_segment(1, body).expect("packet fits");
    }
    let w = u16::try_from(width).expect("width fits");
    let h = u16::try_from(height).expect("height fits");
    encoder.encode(data, w, h, color).expect("encodes");
    match extras.comment {
        Some(text) => insert_comment(&out, text),
        None => out,
    }
}

/// Splices a COM segment right after the start-of-image marker.
fn insert_comment(jpeg: &[u8], text: &[u8]) -> Vec<u8> {
    let length = u16::try_from(text.len() + 2).expect("comment fits");
    let mut segment = vec![0xFF, 0xFE];
    segment.extend(length.to_be_bytes());
    segment.extend(text);
    let mut out = jpeg.get(..2).unwrap_or_default().to_vec();
    out.extend(segment);
    out.extend(jpeg.get(2..).unwrap_or_default());
    out
}

/// A lossless WebP of coordinates in the extended format, with the given chunks.
pub(super) fn webp_extended(
    width: u32,
    height: u32,
    icc: Option<&[u8]>,
    exif: Option<&[u8]>,
    xmp: Option<&[u8]>,
) -> Vec<u8> {
    let simple = webp_coordinates(width, height);
    let vp8l = chunk_payload(&simple, *b"VP8L");
    let mut flags = 0_u8;
    if icc.is_some() {
        flags |= 0x20;
    }
    if exif.is_some() {
        flags |= 0x08;
    }
    if xmp.is_some() {
        flags |= 0x04;
    }
    let mut canvas = [0_u8; 10];
    canvas[0] = flags;
    canvas[4..7].copy_from_slice(&(width - 1).to_le_bytes()[..3]);
    canvas[7..10].copy_from_slice(&(height - 1).to_le_bytes()[..3]);
    let mut body = b"WEBP".to_vec();
    body.extend(riff_chunk(b"VP8X", &canvas));
    if let Some(profile) = icc {
        body.extend(riff_chunk(b"ICCP", profile));
    }
    body.extend(riff_chunk(b"VP8L", &vp8l));
    if let Some(block) = exif {
        body.extend(riff_chunk(b"EXIF", block));
    }
    if let Some(packet) = xmp {
        body.extend(riff_chunk(b"XMP ", packet));
    }
    let mut out = b"RIFF".to_vec();
    out.extend(u32::try_from(body.len()).unwrap_or(0).to_le_bytes());
    out.extend(body);
    out
}

/// A simple lossless WebP of coordinates.
pub(super) fn webp_coordinates(width: u32, height: u32) -> Vec<u8> {
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out)
        .encode(
            &coordinates(width, height),
            width,
            height,
            image_webp::ColorType::Rgb8,
        )
        .expect("encodes");
    out
}

/// The payload of the first RIFF chunk called `kind` in a file.
fn chunk_payload(file: &[u8], kind: [u8; 4]) -> Vec<u8> {
    let at = file
        .windows(4)
        .position(|window| window == kind)
        .unwrap_or(0);
    let size = file.get(at + 4..at + 8).unwrap_or_default();
    let size = usize::try_from(u32::from_le_bytes(size.try_into().unwrap_or([0; 4]))).unwrap_or(0);
    file.get(at + 8..at + 8 + size).unwrap_or_default().to_vec()
}

/// An RGB profile of `length` bytes: a header whose colour space is RGB, then filler.
pub(super) fn rgb_profile(length: usize) -> Vec<u8> {
    gray_or_rgb_profile(length, *b"RGB ")
}

/// A profile of `length` bytes whose colour space is `space` (four bytes).
pub(super) fn gray_or_rgb_profile(length: usize, space: [u8; 4]) -> Vec<u8> {
    let mut profile = vec![0_u8; length];
    for (slot, value) in profile.iter_mut().skip(16).take(4).zip(space) {
        *slot = value;
    }
    for (index, slot) in profile.iter_mut().enumerate().skip(20) {
        *slot = byte(u32::try_from(index).unwrap_or(0));
    }
    profile
}

/// The marker codes of a JPEG's segments, in order, up to the start of the scan.
pub(super) fn jpeg_markers(jpeg: &[u8]) -> Vec<u8> {
    let mut found = Vec::new();
    let mut at = 2;
    while let (Some(&0xFF), Some(&marker)) = (jpeg.get(at), jpeg.get(at + 1)) {
        found.push(marker);
        if marker == 0xDA || marker == 0xD9 {
            break;
        }
        let length = jpeg.get(at + 2..at + 4).unwrap_or_default();
        let length = usize::from(u16::from_be_bytes(length.try_into().unwrap_or([0; 2])));
        at += 2 + length;
    }
    found
}

/// The PNG chunk kinds, in order.
pub(super) fn png_kinds(png: &[u8]) -> Vec<[u8; 4]> {
    let mut kinds = Vec::new();
    let mut at = 8;
    while let Some(length) = png.get(at..at + 4) {
        let Ok(length) = usize::try_from(u32::from_be_bytes(length.try_into().unwrap_or([0; 4])))
        else {
            break;
        };
        let Some(kind) = png.get(at + 4..at + 8) else {
            break;
        };
        kinds.push(kind.try_into().unwrap_or([0; 4]));
        at += 12 + length;
    }
    kinds
}
