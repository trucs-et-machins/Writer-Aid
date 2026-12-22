//! Reads the orientation tag from a TIFF block, bounds-checked. Only the first IFD is read.

const ORIENTATION_TAG: u16 = 0x0112;
const TYPE_SHORT: u16 = 3;
const ENTRY_BYTES: usize = 12;

#[derive(Clone, Copy)]
enum Order {
    Little,
    Big,
}

/// The orientation (1 to 8) in a TIFF block; 1 for anything missing, odd or damaged.
pub(super) fn read_orientation(tiff: &[u8]) -> u8 {
    tag_value(tiff)
        .filter(|value| (1..=8).contains(value))
        .and_then(|value| u8::try_from(value).ok())
        .unwrap_or(1)
}

fn tag_value(tiff: &[u8]) -> Option<u16> {
    let order = match tiff.get(..2)? {
        b"II" => Order::Little,
        b"MM" => Order::Big,
        _ => return None,
    };
    if u16_at(tiff, 2, order)? != 42 {
        return None;
    }
    let ifd = usize::try_from(u32_at(tiff, 4, order)?).ok()?;
    let count = usize::from(u16_at(tiff, ifd, order)?);
    let end = ifd
        .checked_add(2)?
        .checked_add(count.checked_mul(ENTRY_BYTES)?)?;
    if end > tiff.len() {
        return None;
    }
    (0..count).find_map(|index| entry_value(tiff, ifd, index, order))
}

/// The value of an orientation entry at `index` of the IFD at `ifd`, if that entry is one.
fn entry_value(tiff: &[u8], ifd: usize, index: usize, order: Order) -> Option<u16> {
    let entry = ifd
        .checked_add(2)?
        .checked_add(index.checked_mul(ENTRY_BYTES)?)?;
    let tag = u16_at(tiff, entry, order)?;
    let kind = u16_at(tiff, entry.checked_add(2)?, order)?;
    if tag != ORIENTATION_TAG || kind != TYPE_SHORT {
        return None;
    }
    u16_at(tiff, entry.checked_add(8)?, order)
}

fn bytes_at(data: &[u8], at: usize, len: usize) -> Option<&[u8]> {
    data.get(at..at.checked_add(len)?)
}

fn u16_at(data: &[u8], at: usize, order: Order) -> Option<u16> {
    let raw: [u8; 2] = bytes_at(data, at, 2)?.try_into().ok()?;
    Some(match order {
        Order::Little => u16::from_le_bytes(raw),
        Order::Big => u16::from_be_bytes(raw),
    })
}

fn u32_at(data: &[u8], at: usize, order: Order) -> Option<u32> {
    let raw: [u8; 4] = bytes_at(data, at, 4)?.try_into().ok()?;
    Some(match order {
        Order::Little => u32::from_le_bytes(raw),
        Order::Big => u32::from_be_bytes(raw),
    })
}
