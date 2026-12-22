/// Largest picture file accepted, in bytes (25 MiB). Checked before any decoding.
pub(crate) const MAX_INPUT_BYTES: usize = 25 * 1024 * 1024;

/// Largest decoded picture, in bytes (160 MiB), counting the source buffer and any 8-bit copy.
pub(crate) const MAX_DECODED_BYTES: u64 = 160 * 1024 * 1024;

/// Largest working set of a progressive JPEG, in bytes (400 MiB): output plus coefficients.
pub(crate) const MAX_PROGRESSIVE_BYTES: u64 = 400 * 1024 * 1024;

/// Most scans a JPEG may contain.
pub(crate) const MAX_SCANS: u32 = 100;

/// The decoded-size budget as the PNG and JPEG decoders take it, capped to `usize`.
pub(crate) fn decoder_budget() -> usize {
    usize::try_from(MAX_DECODED_BYTES).unwrap_or(usize::MAX)
}

/// Longest side of a kept picture, in pixels. Larger pictures are shrunk to it.
pub(crate) const MAX_SIDE: u32 = 4096;

/// Largest colour profile kept, in bytes (1 MiB). Larger or unreadable profiles are dropped.
pub(crate) const MAX_PROFILE_BYTES: usize = 1024 * 1024;

/// Largest output not refused for size, in bytes (8 MiB), counting the colour profile.
pub(crate) const MAX_OUTPUT_BYTES: usize = 8 * 1024 * 1024;

/// Quality of every new JPEG the gate writes.
pub(crate) const JPEG_QUALITY: u8 = 90;

/// Qualities tried, in order, when a JPEG is over [`MAX_OUTPUT_BYTES`]. The last one is kept.
pub(crate) const JPEG_FALLBACKS: [u8; 3] = [80, 70, 60];
