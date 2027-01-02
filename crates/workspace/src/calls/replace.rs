//! `replace.find`, `replace.run` and `replace.undo` (ADR 0039).
//!
//! Nothing new is stored: each page gets a snapshot, then one write of text and details
//! together, then its marks follow. A page that is no longer as it was listed is left alone.

pub(super) mod around;
mod list;
mod marks;
mod page;
mod run;
mod undo;

use core::hash::{Hash as _, Hasher as _};
use std::hash::DefaultHasher;

use wa_api::saving::CONFLICT_TAG;
use wa_api::{ApiError, ReplaceWhat};
use wa_domain::{Finder, Page, usable};

pub(crate) use self::list::list;
pub(crate) use self::run::run;
pub(crate) use self::undo::{ReplaceUndo, undo};
use crate::state::invalid;

/// The words to look for; refuses a call the screen never sends.
fn finder(what: &ReplaceWhat) -> Result<Finder, ApiError> {
    if !usable(&what.with) {
        return Err(invalid("the new words hold characters that links use"));
    }
    Finder::new(&what.find, what.how).ok_or_else(|| invalid("there is nothing to look for"))
}

/// Whether sync or a stale save made `page` to keep a version, which must stay as it is.
pub(super) fn is_copy(page: &Page) -> bool {
    page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG)
}

/// Names everything a replacement reads on `page`. Never stored, so its form may change.
fn seen(page: &Page) -> String {
    let mut hasher = DefaultHasher::new();
    (&page.body, &page.meta.title, &page.meta.synopsis).hash(&mut hasher);
    format!("{:?}{:?}", page.meta.fields, page.meta.field_changes).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
