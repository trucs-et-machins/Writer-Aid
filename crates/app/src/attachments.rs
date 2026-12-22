//! Encrypted images (ADR 0027): the metadata records held in memory after unlock, their
//! store, and the picture state the screens read. Blobs are never opened here.

mod picture;
mod records;
mod store;
#[cfg(test)]
mod tests;
