//! Untrusted pictures: recognised from their bytes, checked before decoding, decoded to 8-bit.

mod convert;
mod decode;
mod jpeg;
mod limits;
mod picture;
mod png;
mod refusal;
#[cfg(test)]
mod tests;
mod webp;

pub(crate) use decode::recognise;
pub(crate) use limits::{MAX_DECODED_BYTES, MAX_INPUT_BYTES};
pub(crate) use picture::{Channels, Picture};
pub(crate) use refusal::Refusal;
