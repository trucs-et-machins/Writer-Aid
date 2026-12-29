//! The words of a conflict to settle: what kind it is, what it names, and where it is settled.

use wa_api::Conflict;
use wa_domain::{PageId, PinId};

use super::super::super::search::kit::page_href;

/// What a conflict is called, what it names, what it adds, and where it is settled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    /// What kind of conflict it is.
    pub kind: &'static str,
    /// What it names.
    pub title: String,
    /// More about it; empty when none.
    pub note: String,
    /// Where the writer settles it.
    pub href: String,
}

/// The line of one conflict.
pub fn line_of(item: &Conflict) -> Line {
    match item {
        Conflict::Page { id, title } => Line {
            kind: "Page copy",
            title: title.clone(),
            note: String::new(),
            href: page_href(*id),
        },
        Conflict::Relation {
            id: _id,
            page,
            page_title,
            label,
        } => Line {
            kind: "Relationship copy",
            title: page_title.clone(),
            note: label.clone(),
            href: format!("{}?details", page_href(*page)),
        },
        Conflict::Mark {
            id: _id,
            page: _page,
            page_title,
            quote,
        } => Line {
            kind: "Passage mark copy",
            title: named(page_title, "A page that is gone"),
            note: quoted(quote),
            href: "/marks".to_owned(),
        },
        Conflict::StoryMark {
            id: _id,
            page,
            page_title,
            quote,
            found,
        } => Line {
            kind: "Setup or payoff copy",
            title: page_title.clone(),
            note: quoted(quote),
            href: story_href(*page, *found),
        },
        Conflict::Pin {
            id,
            map,
            map_title,
            label,
        } => pin_line(*id, *map, map_title, label),
    }
}

/// The reading view, where a tap on the passage offers Delete; the ledger once it is gone.
fn story_href(page: PageId, found: bool) -> String {
    if found {
        format!("/read?from={page}")
    } else {
        "/ledger".to_owned()
    }
}

/// The line of a pin copy: its map, its label, and its place on the map.
fn pin_line(id: PinId, map: PageId, map_title: &str, label: &str) -> Line {
    Line {
        kind: "Map pin copy",
        title: named(map_title, "A map"),
        note: named(label, "No label"),
        href: format!("/map/{map}?show={id}"),
    }
}

/// The text, or `fallback` when it is empty.
fn named(text: &str, fallback: &str) -> String {
    if text.is_empty() {
        fallback.to_owned()
    } else {
        text.to_owned()
    }
}

/// The passage in quotes, or nothing when it is empty.
fn quoted(quote: &str) -> String {
    if quote.is_empty() {
        String::new()
    } else {
        format!("“{quote}”")
    }
}

#[cfg(test)]
mod tests {
    use wa_api::Conflict;
    use wa_domain::{MarkId, PageId, PinId, RelationId};

    use super::line_of;

    fn id(byte: u8) -> PageId {
        PageId::from_bytes([byte; 16])
    }

    #[test]
    fn each_sort_says_what_it_is_and_where_it_is_settled() {
        let page = line_of(&Conflict::Page {
            id: id(1),
            title: "Night".to_owned(),
        });
        assert_eq!(
            (page.kind, page.href.clone()),
            ("Page copy", format!("/page/{}", id(1))),
            "a page"
        );
        let relation = line_of(&Conflict::Relation {
            id: RelationId::from_bytes([2; 16]),
            page: id(3),
            page_title: "Iris".to_owned(),
            label: "mentor of".to_owned(),
        });
        assert!(relation.href.ends_with("?details"), "{relation:?}");
        assert_eq!(relation.note, "mentor of");
        let reading = line_of(&Conflict::Mark {
            id: MarkId::from_bytes([4; 16]),
            page: id(5),
            page_title: String::new(),
            quote: "The rain".to_owned(),
        });
        assert_eq!(
            (reading.title.as_str(), reading.href.as_str()),
            ("A page that is gone", "/marks")
        );
        let story = line_of(&Conflict::StoryMark {
            id: MarkId::from_bytes([6; 16]),
            page: id(7),
            page_title: "Scene 1".to_owned(),
            quote: String::new(),
            found: false,
        });
        assert_eq!((story.href.as_str(), story.note.as_str()), ("/ledger", ""));
        let pin = line_of(&Conflict::Pin {
            id: PinId::from_bytes([8; 16]),
            map: id(9),
            map_title: "Coast".to_owned(),
            label: String::new(),
        });
        assert_eq!(pin.note, "No label");
        assert!(pin.href.contains("?show="), "{pin:?}");
    }

    #[test]
    fn a_setup_still_in_its_page_is_settled_in_the_reading_view() {
        let attached = line_of(&Conflict::StoryMark {
            id: MarkId::from_bytes([6; 16]),
            page: id(7),
            page_title: "Scene 1".to_owned(),
            quote: "rain".to_owned(),
            found: true,
        });
        assert_eq!(attached.href, format!("/read?from={}", id(7)));
    }
}
