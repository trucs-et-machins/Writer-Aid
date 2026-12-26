//! Encrypted images (ADR 0027): the metadata records held in memory after unlock, their
//! store, and the picture state the screens read. Blobs are never opened here.

pub(crate) mod base64;
pub(crate) mod calls;
pub(crate) mod first;
mod gate;
pub(crate) mod import;
pub(crate) mod progress;
pub(crate) mod purge;
pub(crate) mod queue;
pub(crate) mod read;
pub(crate) mod records;
mod store;
#[cfg(test)]
mod tests;

pub(crate) use records::{Records, fact_of, facts, read_records};
