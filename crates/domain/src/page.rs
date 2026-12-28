//! Pages: the single unit of content, stored as one encrypted file each.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::calendar::StoryCalendar;
use crate::fact::FieldChanges;
use crate::ids::PageId;
use crate::kind::TemplateSpec;
use crate::pin::MapSpec;
use crate::rank::Rank;
use crate::slug::{FieldKey, KindKey};
use crate::story_date::StoryDate;
use crate::time::Timestamp;

/// Unknown keys of a stored object, kept as JSON. Every stored struct has them, so what a
/// newer app version adds survives an edit by this one (ADR 0014).
pub type Extra = BTreeMap<String, serde_json::Value>;

/// One page of the vault: a scene, a character sheet, a note, a template…
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    /// Random id; also the page's file name.
    pub id: PageId,
    /// Everything except the text.
    pub meta: PageMeta,
    /// The text, in Markdown with `[[links]]`, `TK` markers and `%%comments%%`.
    pub body: String,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Page metadata. Unknown keys written by newer app versions are kept in [`PageMeta::extra`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageMeta {
    /// Kind of the page, such as `scene`.
    pub kind: KindKey,
    /// Title shown everywhere; links follow the id, so renaming is free.
    pub title: String,
    /// Parent page in the tree; `None` for top-level pages.
    #[serde(default)]
    pub parent: Option<PageId>,
    /// Position among siblings.
    pub rank: Rank,
    /// Drafting status, for manuscript pages.
    #[serde(default)]
    pub status: Option<Status>,
    /// One-line summary shown in the binder.
    #[serde(default)]
    pub synopsis: String,
    /// Free tags.
    #[serde(default)]
    pub tags: Vec<String>,
    /// Other names (e.g. "the Captain"), used by search and link suggestions.
    #[serde(default)]
    pub aliases: Vec<String>,
    /// Sheet values, keyed by the template's field keys.
    #[serde(default)]
    pub fields: BTreeMap<FieldKey, FieldValue>,
    /// What sheet values become at a story date; `fields` holds what is true before. Added
    /// in 0.7 (ADR 0038).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub field_changes: FieldChanges,
    /// Present only on template pages.
    #[serde(default)]
    pub template: Option<TemplateSpec>,
    /// When the page was created.
    pub created: Timestamp,
    /// When the page last changed.
    pub updated: Timestamp,
    /// When the page was moved to the trash, if it was.
    #[serde(default)]
    pub trashed: Option<Timestamp>,
    /// When it happens in the story (a scene), or a life span (a character). Added in 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub story_date: Option<StoryDate>,
    /// Present only on the story calendar page (kind `calendar`). Added in 0.4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calendar: Option<StoryCalendar>,
    /// Present only on a map page (kind `map`), naming its picture. Added in 0.7 (ADR 0029).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub map: Option<MapSpec>,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Drafting status of a manuscript page, shown as a colored dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    /// Only an idea so far.
    Idea,
    /// First draft written.
    Draft,
    /// Revised at least once.
    Revised,
    /// Done.
    Final,
}

/// A value stored in a sheet field.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum FieldValue {
    /// Short free text.
    Text(String),
    /// Whole number.
    Number(i64),
    /// One option of a choice field.
    Choice(String),
    /// Link to one page.
    Link(PageId),
    /// Links to several pages.
    Links(Vec<PageId>),
}

/// What is stored in a page file: a live page or the marker left by a deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum PageRecord {
    /// A live page (boxed: it is far larger than a tombstone).
    Live(Box<Page>),
    /// A permanently deleted page; kept so deletions sync to every device.
    Gone(Box<Tombstone>),
}

/// Marker left by a permanent deletion.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tombstone {
    /// The deleted page.
    pub id: PageId,
    /// When it was deleted.
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

#[cfg(test)]
mod tests {
    use super::{PageMeta, PageRecord};

    const STORED: &str = r#"{"kind":"scene","title":"Night","rank":"V","created":1,"updated":2,
        "mood":{"weather":"rain"},"pov":["a","b"]}"#;

    #[test]
    fn unknown_keys_survive_a_round_trip() {
        let meta: PageMeta = serde_json::from_str(STORED).unwrap();
        assert_eq!(meta.extra.len(), 2, "both unknown keys are kept");
        let written = serde_json::to_value(&meta).unwrap();
        assert_eq!(
            written["mood"]["weather"], "rain",
            "nested unknown value is written back"
        );
        assert_eq!(written["pov"][1], "b", "unknown list is written back");
        let again: PageMeta = serde_json::from_value(written).unwrap();
        assert_eq!(again, meta, "a second read sees the same metadata");
    }

    #[test]
    fn map_key_survives_a_build_that_does_not_know_it() {
        #[derive(serde::Serialize, serde::Deserialize)]
        struct Probe {
            kind: crate::slug::KindKey,
            #[serde(flatten)]
            extra: super::Extra,
        }
        let text = r#"{"kind":"map","title":"Coast","rank":"V","created":1,"updated":2,
            "map":{"image":"1pj6se48sc43j6kvzvt5g08jrt","grid":4}}"#;
        let probe: Probe = serde_json::from_str(text).unwrap();
        let written: serde_json::Value = serde_json::to_value(&probe).unwrap();
        let original: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(
            written["map"], original["map"],
            "the map key is written back"
        );
        let meta: PageMeta = serde_json::from_str(text).unwrap();
        assert!(meta.map.is_some(), "this build reads it");
    }

    #[test]
    fn page_without_map_serializes_as_on_the_base_branch() {
        let text = r#"{"kind":"scene","title":"Night","rank":"V","created":1,"updated":2,
            "mood":{"weather":"rain"},"pov":["a","b"]}"#;
        let meta: PageMeta = serde_json::from_str(text).unwrap();
        let literal = r#"{"kind":"scene","title":"Night","parent":null,"rank":"V","status":null,"synopsis":"","tags":[],"aliases":[],"fields":{},"template":null,"created":1,"updated":2,"trashed":null,"mood":{"weather":"rain"},"pov":["a","b"]}"#;
        assert_eq!(serde_json::to_string(&meta).unwrap(), literal);
    }

    #[test]
    fn page_without_map_writes_no_map_key() {
        let meta: PageMeta = serde_json::from_str(STORED).unwrap();
        assert!(meta.map.is_none());
        let written = serde_json::to_string(&meta).unwrap();
        assert!(!written.contains("\"map\""), "no map key is written");
    }

    #[test]
    fn tombstones_are_tagged() {
        let text = r#"{"state":"gone","id":"00000000000000000000000001","deleted":5}"#;
        let record: PageRecord = serde_json::from_str(text).unwrap();
        assert!(
            matches!(record, PageRecord::Gone(_)),
            "state tag selects the variant"
        );
        assert_eq!(
            serde_json::to_string(&record).unwrap(),
            text,
            "written back unchanged"
        );
    }
}
