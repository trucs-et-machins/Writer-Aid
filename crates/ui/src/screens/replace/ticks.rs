//! Which places are ticked. A place in doubt starts unticked, any other ticked; only what the
//! writer turned is kept.

use std::collections::{BTreeMap, BTreeSet};

use wa_api::{ReplacePage, ReplaceSpot, SpotAt, TickedPage};
use wa_domain::PageId;

/// A place on one version of a page.
pub type Key = (PageId, String, SpotAt);

/// The name of a place.
pub fn key(page: &ReplacePage, spot: &ReplaceSpot) -> Key {
    (page.page.id, page.seen.clone(), spot.at.clone())
}

/// Whether a place is ticked.
pub fn is_ticked(page: &ReplacePage, spot: &ReplaceSpot, flipped: &BTreeSet<Key>) -> bool {
    spot.doubt.is_none() != flipped.contains(&key(page, spot))
}

/// How many places of one page are ticked.
pub fn on_page(page: &ReplacePage, flipped: &BTreeSet<Key>) -> usize {
    let spots = page.spots.iter();
    spots.filter(|spot| is_ticked(page, spot, flipped)).count()
}

/// Ticked places, and the pages they are on.
pub fn count(pages: &[ReplacePage], flipped: &BTreeSet<Key>) -> (usize, usize) {
    let each = pages.iter().map(|page| on_page(page, flipped));
    each.filter(|n| *n > 0)
        .fold((0, 0), |(spots, some), n| (spots + n, some + 1))
}

/// Ticked places that may read wrong afterwards.
pub fn hinted(pages: &[ReplacePage], flipped: &BTreeSet<Key>) -> usize {
    let each = pages.iter().map(|page| {
        let spots = page.spots.iter().filter(|spot| spot.hint.is_some());
        spots.filter(|spot| is_ticked(page, spot, flipped)).count()
    });
    each.sum()
}

/// What to send: the pages with a ticked place.
pub fn ticked(pages: &[ReplacePage], flipped: &BTreeSet<Key>) -> Vec<TickedPage> {
    let each = pages.iter().map(|page| TickedPage {
        id: page.page.id,
        seen: page.seen.clone(),
        spots: page
            .spots
            .iter()
            .filter(|spot| is_ticked(page, spot, flipped))
            .map(|spot| spot.at.clone())
            .collect(),
    });
    each.filter(|page| !page.spots.is_empty()).collect()
}

/// Ticks or unticks every place of a page.
pub fn set_page(page: &ReplacePage, flipped: &mut BTreeSet<Key>, on: bool) {
    for spot in &page.spots {
        set(page, spot, flipped, on);
    }
}

/// Ticks or unticks every place of the list.
pub fn set_all(pages: &[ReplacePage], flipped: &mut BTreeSet<Key>, on: bool) {
    for page in pages {
        set_page(page, flipped, on);
    }
}

/// What is turned on a list made right after a replacement: nothing is ticked, so a second
/// press never replaces inside the new words.
pub fn rested(pages: &[ReplacePage]) -> BTreeSet<Key> {
    let mut flipped = BTreeSet::new();
    set_all(pages, &mut flipped, false);
    flipped
}

/// Ticks or unticks one place.
pub fn set(page: &ReplacePage, spot: &ReplaceSpot, flipped: &mut BTreeSet<Key>, on: bool) {
    let key = key(page, spot);
    if on == spot.doubt.is_none() {
        flipped.remove(&key);
    } else {
        flipped.insert(key);
    }
}

/// The choices that still hold for a new list of the same words. Of a page that changed
/// since the writer chose on it, no place is ticked: nothing left out comes back by itself.
pub fn carried(old: &BTreeSet<Key>, pages: &[ReplacePage]) -> BTreeSet<Key> {
    let seen: BTreeMap<PageId, &String> = old.iter().map(|(id, seen, _)| (*id, seen)).collect();
    let mut kept = BTreeSet::new();
    for page in pages {
        match seen.get(&page.page.id) {
            Some(seen) if **seen == page.seen => {
                let spots = page.spots.iter().map(|spot| key(page, spot));
                kept.extend(spots.filter(|key| old.contains(key)));
            },
            Some(_) => set_page(page, &mut kept, false),
            None => {},
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use wa_api::{Excerpt, PageSummary, ReplacePage, ReplaceSpot, SpotAt, SpotDoubt, SpotPlace};
    use wa_domain::{KindKey, PageId, Timestamp};

    use super::{carried, count, is_ticked, on_page, rested, set, set_all, set_page, ticked};

    fn spot(offset: u32, doubt: Option<SpotDoubt>) -> ReplaceSpot {
        ReplaceSpot {
            at: SpotAt {
                place: SpotPlace::Text,
                offset,
            },
            label: None,
            excerpt: Excerpt::default(),
            becomes: String::new(),
            comment: false,
            doubt,
            hint: None,
        }
    }

    fn page(id: u8, seen: &str) -> ReplacePage {
        ReplacePage {
            page: PageSummary {
                id: PageId::from_bytes([id; 16]),
                title: String::new(),
                kind: KindKey::new("scene").unwrap(),
                status: None,
                synopsis: String::new(),
                words: 0,
                updated: Timestamp::from_millis(0),
            },
            under: None,
            seen: seen.to_owned(),
            spots: vec![
                spot(0, None),
                spot(9, Some(SpotDoubt::Lowercase)),
                spot(20, None),
            ],
        }
    }

    #[test]
    fn doubtful_places_start_unticked_and_choices_turn_them() {
        let pages = [page(1, "a"), page(2, "a")];
        let mut flipped = BTreeSet::new();
        assert_eq!(count(&pages, &flipped), (4, 2), "the sure ones");
        set(&pages[0], &pages[0].spots[1], &mut flipped, true);
        set_page(&pages[1], &mut flipped, false);
        assert_eq!(count(&pages, &flipped), (3, 1));
        let sent = ticked(&pages, &flipped);
        assert_eq!((sent.len(), sent[0].spots.len()), (1, 3), "one page");
        set(&pages[0], &pages[0].spots[1], &mut flipped, false);
        set_page(&pages[1], &mut flipped, true);
        assert_eq!(count(&pages, &flipped), (5, 2), "every place of the second");
    }

    #[test]
    fn nothing_is_ticked_after_a_replacement() {
        let pages = [page(1, "a"), page(2, "a")];
        let mut flipped = rested(&pages);
        assert_eq!(
            count(&pages, &flipped),
            (0, 0),
            "a second press does nothing"
        );
        set_all(&pages, &mut flipped, true);
        assert_eq!(count(&pages, &flipped), (6, 2), "one tick for all");
    }

    #[test]
    fn choices_hold_for_the_same_text_only() {
        let old = [page(1, "a"), page(2, "a"), page(3, "a")];
        let mut flipped = BTreeSet::new();
        set(&old[0], &old[0].spots[0], &mut flipped, false);
        set(&old[1], &old[1].spots[0], &mut flipped, false);
        let new = [page(1, "a"), page(2, "changed"), page(3, "changed")];
        let kept = carried(&flipped, &new);
        assert!(!is_ticked(&new[0], &new[0].spots[0], &kept), "kept");
        assert_eq!(on_page(&new[1], &kept), 0, "the writer looks again");
        assert_eq!(on_page(&new[2], &kept), 2, "nothing was chosen there");
    }
}
