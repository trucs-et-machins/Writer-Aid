//! The page a device's "what happens next?" note becomes when its state loses (ADR 0013).

use wa_domain::{Id, KindKey, Page, PageMeta, Rank, Timestamp, builtin};

use crate::error::AppError;
use crate::load::Object;

/// A note with the "what happens next?" text of a device's state. Its word counts and last
/// position are not writing and are not kept.
pub(super) fn note_page(object: Object, body: String, now: Timestamp) -> Result<Page, AppError> {
    let meta = PageMeta {
        kind: KindKey::new(builtin::NOTE).map_err(|_err| AppError::Malformed)?,
        title: "What happens next?".to_owned(),
        parent: None,
        rank: Rank::initial(),
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: std::collections::BTreeMap::new(),
        template: None,
        created: now,
        updated: now,
        trashed: None,
        field_changes: std::collections::BTreeMap::new(),
        story_date: None,
        calendar: None,
        map: None,
        extra: std::collections::BTreeMap::new(),
    };
    Ok(Page {
        id: Id::from_bytes(object.id),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    })
}
