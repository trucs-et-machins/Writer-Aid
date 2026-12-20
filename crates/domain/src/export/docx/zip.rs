//! A minimal zip writer: stored (uncompressed) entries, enough for a `.docx`.
//!
//! Every entry is dated 1980-01-01 so the same manuscript always gives the same bytes.

/// MS-DOS date of 1980-01-01, the earliest a zip can say.
const DOS_DATE: u16 = 0x0021;
/// Version 2.0: what a stored entry needs.
const VERSION: u16 = 20;

/// One entry already written: where its local header starts and what it holds.
#[derive(Debug)]
struct Entry {
    name: String,
    crc: u32,
    size: u32,
    offset: u32,
}

/// A zip archive being written in memory.
#[derive(Debug, Default)]
pub(super) struct Zip {
    out: Vec<u8>,
    entries: Vec<Entry>,
}

impl Zip {
    /// Adds a file named `name` (ASCII, `/` between folders) holding `data`.
    pub(super) fn add(&mut self, name: &str, data: &[u8]) {
        let entry = Entry {
            name: name.to_owned(),
            crc: crc32(data),
            size: len32(data.len()),
            offset: len32(self.out.len()),
        };
        self.u32(0x0403_4B50);
        self.u16(VERSION);
        self.common(&entry);
        self.out.extend_from_slice(entry.name.as_bytes());
        self.out.extend_from_slice(data);
        self.entries.push(entry);
    }

    /// The finished archive: the entries, the central directory and its end record.
    pub(super) fn finish(mut self) -> Vec<u8> {
        let start = len32(self.out.len());
        let entries = std::mem::take(&mut self.entries);
        for entry in &entries {
            self.u32(0x0201_4B50);
            self.u16(VERSION);
            self.u16(VERSION);
            self.common(entry);
            self.u16(0);
            self.u16(0);
            self.u16(0);
            self.u32(0);
            self.u32(entry.offset);
            self.out.extend_from_slice(entry.name.as_bytes());
        }
        let size = len32(self.out.len()).saturating_sub(start);
        let count = u16::try_from(entries.len()).unwrap_or(u16::MAX);
        self.u32(0x0605_4B50);
        self.u16(0);
        self.u16(0);
        self.u16(count);
        self.u16(count);
        self.u32(size);
        self.u32(start);
        self.u16(0);
        self.out
    }

    /// The fields local headers and central records share, from flags to extra length.
    fn common(&mut self, entry: &Entry) {
        self.u16(0);
        self.u16(0);
        self.u16(0);
        self.u16(DOS_DATE);
        self.u32(entry.crc);
        self.u32(entry.size);
        self.u32(entry.size);
        self.u16(u16::try_from(entry.name.len()).unwrap_or(u16::MAX));
        self.u16(0);
    }

    fn u16(&mut self, value: u16) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }

    fn u32(&mut self, value: u32) {
        self.out.extend_from_slice(&value.to_le_bytes());
    }
}

/// A length as zip stores it. Manuscripts stay far below 4 GiB.
fn len32(len: usize) -> u32 {
    u32::try_from(len).unwrap_or(u32::MAX)
}

/// The CRC-32 (IEEE) of `data`, bit by bit: fast enough for a book.
pub(super) fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::{Zip, crc32};

    #[test]
    fn crc32_matches_the_check_value() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926, "standard check value");
        assert_eq!(crc32(b""), 0, "empty");
    }

    #[test]
    fn an_empty_archive_is_only_the_end_record() {
        let bytes = Zip::default().finish();
        assert_eq!(bytes.len(), 22, "end of central directory only");
        assert_eq!(
            bytes.get(..4),
            Some(&[0x50, 0x4B, 0x05, 0x06][..]),
            "signature"
        );
    }

    #[test]
    fn entries_are_stored_as_given() {
        let mut zip = Zip::default();
        zip.add("a.txt", b"hello");
        let bytes = zip.finish();
        let local = bytes.get(..30 + 5 + 5).unwrap_or_default();
        assert_eq!(local.get(30..35), Some(&b"a.txt"[..]), "name");
        assert_eq!(local.get(35..), Some(&b"hello"[..]), "data, uncompressed");
    }
}
