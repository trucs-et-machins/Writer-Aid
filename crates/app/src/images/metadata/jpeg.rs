//! JPEG: the first `Exif` APP1 segment before the scan, and the ICC profile from jpeg-decoder.

/// The EXIF block (with its prefix) and the ICC profile of a JPEG, each if present.
pub(super) fn read(bytes: &[u8]) -> (Option<Vec<u8>>, Option<Vec<u8>>) {
    (exif(bytes), icc(bytes))
}

/// The payload of the first APP1 segment that starts with `Exif\0\0`, before the scan.
fn exif(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut at = 2_usize;
    loop {
        if bytes.get(at)? != &0xFF {
            return None;
        }
        let marker = *bytes.get(at.checked_add(1)?)?;
        match marker {
            0xFF => at = at.checked_add(1)?,
            0xDA | 0xD9 => return None,
            0x01 | 0xD0..=0xD8 => at = at.checked_add(2)?,
            _ => {
                let len = usize::from(u16::from_be_bytes(
                    bytes.get(at + 2..at + 4)?.try_into().ok()?,
                ));
                let end = at.checked_add(2)?.checked_add(len)?;
                let payload = bytes.get(at + 4..end)?;
                if len >= 2 && marker == 0xE1 && payload.starts_with(b"Exif\0\0") {
                    return Some(payload.to_vec());
                }
                at = end;
            },
        }
    }
}

/// The ICC profile assembled from the APP2 segments, if jpeg-decoder reads one.
fn icc(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = jpeg_decoder::Decoder::new(bytes);
    decoder.read_info().ok()?;
    decoder.icc_profile()
}
