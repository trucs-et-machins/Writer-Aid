//! A page with nothing filled in.

use std::collections::BTreeMap;

use wa_domain::{KindKey, PageMeta, Rank, Timestamp};

/// Metadata of a new top-level page with nothing filled in yet.
pub(crate) fn blank_meta(kind: KindKey, title: String, now: Timestamp) -> PageMeta {
    PageMeta {
        kind,
        title,
        parent: None,
        rank: Rank::initial(),
        status: None,
        synopsis: String::new(),
        tags: Vec::new(),
        aliases: Vec::new(),
        fields: BTreeMap::new(),
        template: None,
        created: now,
        updated: now,
        trashed: None,
        field_changes: BTreeMap::new(),
        story_date: None,
        calendar: None,
        map: None,
        extra: BTreeMap::new(),
    }
}
