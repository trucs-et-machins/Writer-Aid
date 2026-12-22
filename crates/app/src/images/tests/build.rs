//! Synthetic pictures built in memory; no photographs are committed.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::codecs::webp::WebPEncoder;
use image::{ExtendedColorType, ImageEncoder};

fn pixels(width: u32, height: u32) -> usize {
    usize::try_from(width).expect("width fits") * usize::try_from(height).expect("height fits")
}

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).expect("chunk under 4 GiB")
}

/// A solid 8-bit RGBA PNG.
pub(super) fn png_rgba(width: u32, height: u32) -> Vec<u8> {
    let data = [12, 34, 56, 255].repeat(pixels(width, height));
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(&data, width, height, ExtendedColorType::Rgba8)
        .expect("encodes");
    out
}

/// A solid 16-bit RGBA PNG whose samples are 0x1234, 0x5678, 0x9ABC and 0xFFFF.
pub(super) fn png_rgba16(width: u32, height: u32) -> Vec<u8> {
    let samples = [0x1234_u16, 0x5678, 0x9ABC, 0xFFFF].repeat(pixels(width, height));
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_ne_bytes())
        .collect();
    let mut out = Vec::new();
    PngEncoder::new(&mut out)
        .write_image(&data, width, height, ExtendedColorType::Rgba16)
        .expect("encodes");
    out
}

/// A solid RGB JPEG at quality 90.
pub(super) fn jpeg_rgb(width: u32, height: u32) -> Vec<u8> {
    let data = [200, 40, 40].repeat(pixels(width, height));
    let mut out = Vec::new();
    JpegEncoder::new_with_quality(&mut out, 90)
        .write_image(&data, width, height, ExtendedColorType::Rgb8)
        .expect("encodes");
    out
}

/// A lossless RGBA WebP.
pub(super) fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
    let data = [10, 20, 30, 255].repeat(pixels(width, height));
    let mut out = Vec::new();
    WebPEncoder::new_lossless(&mut out)
        .write_image(&data, width, height, ExtendedColorType::Rgba8)
        .expect("encodes");
    out
}

/// An 8-bit RGBA PNG header with an empty IDAT and IEND: the size it declares, nothing else.
pub(super) fn png_header(width: u32, height: u32) -> Vec<u8> {
    png_header_as(width, height, 8, 6)
}

/// A PNG header with the given bit depth and colour type, and an empty IDAT and IEND.
pub(super) fn png_header_as(width: u32, height: u32, depth: u8, colour: u8) -> Vec<u8> {
    let mut out = png_ihdr(width, height, depth, colour);
    out.extend(png_chunk(b"IDAT", &[0x78, 0x9C, 0x03, 0, 0, 0, 0, 1]));
    out.extend(png_chunk(b"IEND", &[]));
    out
}

/// The PNG signature and IHDR only.
pub(super) fn png_ihdr(width: u32, height: u32, depth: u8, colour: u8) -> Vec<u8> {
    let mut data = width.to_be_bytes().to_vec();
    data.extend(height.to_be_bytes());
    data.extend([depth, colour, 0, 0, 0]);
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    out.extend(png_chunk(b"IHDR", &data));
    out
}

/// A 1x1 RGBA PNG with one extra chunk placed right after IHDR.
pub(super) fn png_with_chunk(kind: &[u8], body: &[u8]) -> Vec<u8> {
    let mut png = png_rgba(1, 1);
    let chunk = png_chunk(kind, body);
    png.splice(33..33, chunk);
    png
}

/// A zlib stream that inflates to 1 + 258 × `matches` zero bytes, in about 13 bits per 258 bytes.
pub(super) fn zlib_zeros(matches: u32) -> Vec<u8> {
    let mut bits = Bits::default();
    bits.value(1, 1);
    bits.value(1, 2);
    bits.code(0x30, 8);
    for _ in 0..matches {
        bits.code(0xC5, 8);
        bits.code(0, 5);
    }
    bits.code(0, 7);
    let count = 1 + 258 * u64::from(matches);
    let adler = (u32::try_from(count % 65_521).expect("below 65521") << 16) | 1;
    let mut out = vec![0x78, 0x01];
    out.extend(bits.out);
    out.extend(adler.to_be_bytes());
    out
}

/// LSB-first bit packing for DEFLATE.
#[derive(Default)]
struct Bits {
    out: Vec<u8>,
    count: usize,
}

impl Bits {
    fn bit(&mut self, bit: u32) {
        if self.count.is_multiple_of(8) {
            self.out.push(0);
        }
        if bit != 0 {
            let last = self.out.len() - 1;
            self.out[last] |= 1 << (self.count % 8);
        }
        self.count += 1;
    }

    fn value(&mut self, value: u32, width: u32) {
        for index in 0..width {
            self.bit((value >> index) & 1);
        }
    }

    fn code(&mut self, code: u32, width: u32) {
        for index in (0..width).rev() {
            self.bit((code >> index) & 1);
        }
    }
}

/// A PNG with an `acTL` chunk after IHDR, which makes it an APNG.
pub(super) fn apng(width: u32, height: u32) -> Vec<u8> {
    let mut png = png_rgba(width, height);
    let actl = png_chunk(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0]);
    png.splice(33..33, actl);
    png
}

/// A JPEG whose first frame header declares four components, as CMYK files do.
pub(super) fn four_component_jpeg(width: u32, height: u32) -> Vec<u8> {
    let mut jpeg = jpeg_rgb(width, height);
    let sof = jpeg
        .windows(2)
        .position(|pair| pair == [0xFF, 0xC0])
        .expect("baseline frame header");
    jpeg[sof + 9] = 4;
    jpeg
}

/// A WebP with the animation flag, one frame and an `ANIM` chunk.
pub(super) fn animated_webp(width: u32, height: u32) -> Vec<u8> {
    let still = webp_lossless(1, 1);
    let at = still
        .windows(4)
        .position(|kind| kind == b"VP8L")
        .expect("lossless frame");
    let size = u32::from_le_bytes([still[at + 4], still[at + 5], still[at + 6], still[at + 7]]);
    let padded = usize::try_from(size + (size & 1)).expect("frame fits");
    let frame = &still[at..at + 8 + padded];

    let mut anmf = vec![0; 6];
    anmf.extend(le24(width - 1));
    anmf.extend(le24(height - 1));
    anmf.extend([0; 4]);
    anmf.extend(frame);

    let mut canvas = vec![0x02, 0, 0, 0];
    canvas.extend(le24(width - 1));
    canvas.extend(le24(height - 1));

    let mut body = riff_chunk(b"VP8X", &canvas);
    body.extend(riff_chunk(b"ANIM", &[0; 6]));
    body.extend(riff_chunk(b"ANMF", &anmf));
    let mut file = b"RIFF".to_vec();
    file.extend(len_u32(body.len() + 4).to_le_bytes());
    file.extend(b"WEBP");
    file.extend(body);
    file
}

fn le24(value: u32) -> [u8; 3] {
    let [a, b, c, _] = value.to_le_bytes();
    [a, b, c]
}

fn riff_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_vec();
    out.extend(len_u32(data.len()).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

fn png_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = len_u32(data.len()).to_be_bytes().to_vec();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[4..]);
    out.extend(crc.to_be_bytes());
    out
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
