//! Untrusted pictures: recognised from their bytes, checked before decoding, decoded to 8-bit,
//! then cleaned (oriented, shrunk, re-encoded with no metadata but the colour profile).

mod clean;
mod convert;
mod decode;
mod jpeg;
mod limits;
mod metadata;
mod orient;
mod output;
mod picture;
mod png;
mod progress;
mod refusal;
mod shrink;
#[cfg(test)]
mod tests;
mod webp;

pub(crate) use clean::{CleanImage, ingest};
pub(crate) use decode::recognise;
pub(crate) use limits::{MAX_DECODED_BYTES, MAX_INPUT_BYTES};
pub(crate) use output::OutputFormat;
pub(crate) use picture::{Channels, Picture};
pub(crate) use refusal::Refusal;
