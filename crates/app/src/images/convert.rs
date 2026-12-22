/// Rounds big-endian 16-bit samples to 8 bits, the nearest value of `sample / 257`.
pub(super) fn sixteen_to_eight(raw: &[u8]) -> Vec<u8> {
    raw.as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let value = u32::from(u16::from_be_bytes(*pair));
            u8::try_from((value + 128) / 257).unwrap_or(u8::MAX)
        })
        .collect()
}

/// Repeats each grey sample into red, green and blue.
pub(super) fn grey_to_rgb(grey: &[u8]) -> Vec<u8> {
    grey.iter()
        .flat_map(|&value| [value, value, value])
        .collect()
}

/// Turns grey and alpha pairs into red, green, blue and alpha.
pub(super) fn grey_alpha_to_rgba(pairs: &[u8]) -> Vec<u8> {
    pairs
        .as_chunks::<2>()
        .0
        .iter()
        .flat_map(|&[value, alpha]| [value, value, value, alpha])
        .collect()
}
