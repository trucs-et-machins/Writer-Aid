//! Untrusted pictures: recognised from their bytes, checked before decoding, decoded to 8-bit.

mod decode;
mod jpeg;
mod limits;
mod refusal;
#[cfg(test)]
mod tests;

pub use decode::decode;
pub use limits::{MAX_DECODED_BYTES, MAX_INPUT_BYTES};
pub use refusal::Refusal;
