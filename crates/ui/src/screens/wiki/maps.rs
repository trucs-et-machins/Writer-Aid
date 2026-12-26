//! Maps in the wiki (ADR 0029): where a map row opens, and the line and hint a map shows
//! from `map.list`.

use wa_api::{MapSummary, PageSummary, PictureState};
use wa_domain::{KindKey, PageId, builtin};

/// What the Maps group says when it has no map yet.
pub const EMPTY_HINT: &str = "A map is a picture with pages pinned on it: a harbour with its characters, a city with its places.";

/// Where a row of `kind` opens: a map its map screen, any other page its page.
pub fn page_href(kind: &KindKey, id: PageId) -> String {
    if kind.as_str() == builtin::MAP {
        map_href(id)
    } else {
        format!("/page/{id}")
    }
}

/// The address of the map screen of `id`.
pub fn map_href(id: PageId) -> String {
    format!("/map/{id}")
}

/// The pin count as the wiki says it: "No pins yet", "1 pin", "3 pins".
pub fn pins_word(count: u32) -> String {
    match count {
        0 => "No pins yet".to_owned(),
        1 => "1 pin".to_owned(),
        n => format!("{n} pins"),
    }
}

/// The line under a map's title and the hint at its end, if it needs one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MapLine {
    /// The pin count; empty until the map is known.
    pub pins: String,
    /// What to settle or add; none when the map is in order.
    pub hint: Option<String>,
}

/// The line of a map row: the pin count, and a hint for pins to settle or a missing picture.
/// Rows of other kinds get none.
pub fn map_line(page: &PageSummary, maps: &[MapSummary]) -> MapLine {
    if page.kind.as_str() != builtin::MAP {
        return MapLine::default();
    }
    maps.iter()
        .find(|map| map.id == page.id)
        .map_or_else(MapLine::default, line_of)
}

/// The line of one map, as `map.list` describes it.
pub fn line_of(map: &MapSummary) -> MapLine {
    MapLine {
        pins: pins_word(map.pins),
        hint: hint_of(map),
    }
}

/// The hint for a map: pins to settle first, then the picture.
fn hint_of(map: &MapSummary) -> Option<String> {
    if map.conflicts > 0 {
        let n = map.conflicts;
        return Some(if n == 1 {
            "1 pin to settle".to_owned()
        } else {
            format!("{n} pins to settle")
        });
    }
    match map.picture {
        None => Some("No picture yet".to_owned()),
        Some(PictureState::Removed) => Some("Picture removed".to_owned()),
        Some(PictureState::Damaged) => Some("Picture won't open".to_owned()),
        Some(PictureState::Here | PictureState::NotYet) => None,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{MapSummary, PictureState};
    use wa_domain::PageId;

    use super::{line_of, pins_word};

    fn map(pins: u32, conflicts: u32, picture: Option<PictureState>) -> MapSummary {
        MapSummary {
            id: PageId::from_bytes([1; 16]),
            title: "Harbour".to_owned(),
            picture,
            pins,
            conflicts,
        }
    }

    #[test]
    fn pin_counts_read_plainly() {
        assert_eq!(pins_word(0), "No pins yet", "none");
        assert_eq!(pins_word(1), "1 pin", "one");
        assert_eq!(pins_word(3), "3 pins", "many");
    }

    #[test]
    fn a_map_with_a_picture_and_no_conflict_has_no_hint() {
        let line = line_of(&map(3, 0, Some(PictureState::Here)));
        assert_eq!(line.pins, "3 pins", "count");
        assert_eq!(line.hint, None, "in order");
    }

    #[test]
    fn pins_to_settle_come_before_the_picture() {
        let line = line_of(&map(3, 2, None));
        assert_eq!(
            line.hint.as_deref(),
            Some("2 pins to settle"),
            "conflicts first"
        );
        assert_eq!(
            line_of(&map(3, 1, None)).hint.as_deref(),
            Some("1 pin to settle"),
            "one"
        );
    }

    #[test]
    fn a_map_without_a_picture_says_so() {
        assert_eq!(
            line_of(&map(0, 0, None)).hint.as_deref(),
            Some("No picture yet"),
            "no picture"
        );
        assert_eq!(
            line_of(&map(0, 0, Some(PictureState::Removed)))
                .hint
                .as_deref(),
            Some("Picture removed"),
            "removed"
        );
    }
}
