//! Synthetic pictures built in memory; no photographs are committed.

use jpeg_encoder::{ColorType as JpegColor, Encoder as JpegEncoder};
use png::{BitDepth, ColorType as PngColor, Info};

fn pixels(width: u32, height: u32) -> usize {
    usize::try_from(width).expect("width fits") * usize::try_from(height).expect("height fits")
}

fn len_u32(len: usize) -> u32 {
    u32::try_from(len).expect("chunk under 4 GiB")
}

/// Encodes raw samples as a PNG with the given colour type and depth; `data` is packed as PNG
/// stores it (big-endian for 16 bits, bits packed MSB first below 8).
pub(super) fn png_with(
    width: u32,
    height: u32,
    color: PngColor,
    depth: BitDepth,
    data: &[u8],
) -> Vec<u8> {
    let mut info = Info::with_size(width, height);
    info.color_type = color;
    info.bit_depth = depth;
    png_info(info, data)
}

/// Encodes raw samples as a PNG described by `info` (palette, transparency, interlacing).
pub(super) fn png_info(info: Info<'static>, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let encoder = png::Encoder::with_info(&mut out, info).expect("info is valid");
    let mut writer = encoder.write_header().expect("header written");
    writer.write_image_data(data).expect("data written");
    writer.finish().expect("finished");
    out
}

/// A solid 8-bit RGBA PNG.
pub(super) fn png_rgba(width: u32, height: u32) -> Vec<u8> {
    let data = [12, 34, 56, 255].repeat(pixels(width, height));
    png_with(width, height, PngColor::Rgba, BitDepth::Eight, &data)
}

/// A solid 16-bit RGBA PNG whose samples are 0x1234, 0x5678, 0x9ABC and 0xFFFF.
pub(super) fn png_rgba16(width: u32, height: u32) -> Vec<u8> {
    let samples = [0x1234_u16, 0x5678, 0x9ABC, 0xFFFF].repeat(pixels(width, height));
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_be_bytes())
        .collect();
    png_with(width, height, PngColor::Rgba, BitDepth::Sixteen, &data)
}

/// A JPEG of the given colour type from raw samples, baseline or progressive.
pub(super) fn jpeg_with(
    width: u32,
    height: u32,
    color: JpegColor,
    data: &[u8],
    progressive: bool,
) -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = JpegEncoder::new(&mut out, 90);
    encoder.set_progressive(progressive);
    let w = u16::try_from(width).expect("width fits a JPEG frame");
    let h = u16::try_from(height).expect("height fits a JPEG frame");
    encoder.encode(data, w, h, color).expect("encodes");
    out
}

/// A solid RGB JPEG at quality 90.
pub(super) fn jpeg_rgb(width: u32, height: u32) -> Vec<u8> {
    let data = [200, 40, 40].repeat(pixels(width, height));
    jpeg_with(width, height, JpegColor::Rgb, &data, false)
}

/// A lossless RGBA WebP.
pub(super) fn webp_lossless(width: u32, height: u32) -> Vec<u8> {
    let data = [10, 20, 30, 255].repeat(pixels(width, height));
    let mut out = Vec::new();
    image_webp::WebPEncoder::new(&mut out)
        .encode(&data, width, height, image_webp::ColorType::Rgba8)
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

/// A PNG with an `acTL` chunk after IHDR, which makes it an APNG.
pub(super) fn apng(width: u32, height: u32) -> Vec<u8> {
    let mut png = png_rgba(width, height);
    let actl = png_chunk(b"acTL", &[0, 0, 0, 1, 0, 0, 0, 0]);
    png.splice(33..33, actl);
    png
}

/// A JPEG with four colour components (CMYK), as such files are written.
pub(super) fn four_component_jpeg(width: u32, height: u32) -> Vec<u8> {
    let data = [0, 80, 80, 0].repeat(pixels(width, height));
    jpeg_with(width, height, JpegColor::Cmyk, &data, false)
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

pub(super) fn riff_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_vec();
    out.extend(len_u32(data.len()).to_le_bytes());
    out.extend(data);
    if data.len() % 2 == 1 {
        out.push(0);
    }
    out
}

pub(super) fn png_chunk(kind: &[u8], data: &[u8]) -> Vec<u8> {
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

/// A 1x1 RGBA PNG with the given chunks, in order, placed right after IHDR.
pub(super) fn png_with_chunks(chunks: &[(&[u8], &[u8])]) -> Vec<u8> {
    let mut png = png_rgba(1, 1);
    let body: Vec<u8> = chunks
        .iter()
        .flat_map(|(kind, data)| png_chunk(kind, data))
        .collect();
    png.splice(33..33, body);
    png
}
