//! In-memory search for Writer Aid: fuzzy titles and full text.
//!
//! Nothing here is ever persisted; the owner rebuilds an [`Index`] at unlock.

mod emphasis;
mod fuzzy;
mod index;
mod norm;
mod plain;
mod snippet;
mod text;
mod titles;
mod words;

#[cfg(test)]
mod tests;

pub use index::{Index, SearchDoc};
pub use plain::readable_tk;
pub use text::TextMatch;
pub use titles::TitleMatch;
