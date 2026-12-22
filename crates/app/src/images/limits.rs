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
