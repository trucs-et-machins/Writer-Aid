/// Largest picture file accepted, in bytes (25 MiB). Checked before any decoding.
pub(crate) const MAX_INPUT_BYTES: usize = 25 * 1024 * 1024;

/// Largest decoded picture, in bytes (160 MiB). Read from each header before decoding and
/// also used as the decoder's allocation limit.
pub(crate) const MAX_DECODED_BYTES: u64 = 160 * 1024 * 1024;
