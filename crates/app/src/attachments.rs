//! Encrypted images (ADR 0027): the metadata records held in memory after unlock, their
//! store, and the picture state the screens read. Blobs are never opened here.

#[expect(
    dead_code,
    reason = "no caller until the image import calls the device check (PR #89 and after)"
)]
mod gate;
pub(crate) mod records;
mod store;
#[cfg(test)]
mod tests;

pub(crate) use records::{Records, read_records};
