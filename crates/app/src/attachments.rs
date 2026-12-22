//! Encrypted images (ADR 0027): the metadata records held in memory after unlock, their
//! store, and the picture state the screens read. Blobs are never opened here.

pub(crate) mod records;
mod store;
#[cfg(test)]
mod tests;

pub(crate) use records::{Records, read_records};
