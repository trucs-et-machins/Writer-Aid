//! Hand-made zlib streams for the decompression-bomb tests.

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
