/// The number of colour components in the first frame header, read before any scan data.
///
/// `None` when no frame header comes first, or the bytes are not a JPEG stream.
pub(super) fn components(bytes: &[u8]) -> Option<u8> {
    let mut at = 2;
    if bytes.get(..2)? != [0xFF, 0xD8] {
        return None;
    }
    loop {
        if *bytes.get(at)? != 0xFF {
            return None;
        }
        let marker = *bytes.get(at + 1)?;
        match marker {
            0xFF => at += 1,
            0x01 | 0xD0..=0xD8 => at += 2,
            0xDA | 0xD9 => return None,
            _ => {
                if is_frame(marker) {
                    return bytes.get(at + 9).copied();
                }
                let len = u16::from_be_bytes([*bytes.get(at + 2)?, *bytes.get(at + 3)?]);
                at += 2 + usize::from(len);
            },
        }
    }
}

/// Whether a marker starts a frame header (SOF), excluding DHT, JPG and DAC.
const fn is_frame(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xCF) && !matches!(marker, 0xC4 | 0xC8 | 0xCC)
}
