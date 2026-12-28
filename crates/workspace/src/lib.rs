//! Writer Aid service layer: the in-memory workspace that answers every content call.
//!
//! A [`Workspace`] holds the decrypted pages, snapshots and device states while the
//! vault is unlocked, keeps a search index and derived data (backlinks, titles, word
//! counts) up to date, and answers `wa-api` requests through [`Workspace::handle`].
//! Every change is written at once through a [`Store`], which the app implements
//! with encryption; [`MemoryStore`] serves tests and the browser demo.
//! Read `AGENTS.md` next to this crate before changing anything.

mod backlinks;
mod calls;
mod ctx;
mod cuts;
mod debug;
#[cfg(feature = "demo")]
mod demo;
mod devices;
mod dispatch;
mod hooks;
mod loaded;
mod marks;
mod pictures;
mod pins;
mod relations;
mod rescue;
mod seed;
mod state;
mod store;
mod text;
mod tree;
mod workspace;

#[cfg(test)]
mod tests;

pub use cuts::Cuts;
#[cfg(feature = "demo")]
pub use demo::{demo_image_id, demo_page_id};
pub use devices::Devices;
pub use hooks::{is_copy_of, is_mark_copy_of};
pub use loaded::Loaded;
pub use marks::Marks;
pub use pictures::PictureFact;
pub use pins::{PinDraft, Pins};
pub use relations::Relations;
pub use store::{MemoryStore, Store, StoreError};
pub use workspace::Workspace;
