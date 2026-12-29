//! The rules of a title search: what Enter does, given what is typed, the newest answer and
//! the highlighted row. Pure, so they are tested without a screen.

use wa_api::TitleHit;
use wa_domain::PageId;

/// What Enter opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    /// An existing page.
    Page(PageId),
    /// A new note with this title.
    Create(String),
}

/// What Enter does now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pick {
    /// The reply to what is typed has not come yet.
    Wait,
    /// Open this.
    Open(Choice),
    /// Nothing to open.
    Nothing,
}

/// What a press of Enter does before anything is looked up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    /// Enter was already pressed for this text.
    Ignore,
    /// The search for this text failed: ask again, then act.
    AskAgain,
    /// Act on the newest answer, or wait for it.
    Decide,
}

/// `held` is the text an Enter is already held for, `failed` the text whose search failed.
pub fn press(held: Option<&str>, failed: Option<&str>, text: &str) -> Press {
    if held == Some(text) {
        Press::Ignore
    } else if failed == Some(text) {
        Press::AskAgain
    } else {
        Press::Decide
    }
}

/// What Enter does for `text`. `answered` is the text the newest reply answers, `rows` the
/// hits that may be chosen, `at` the highlighted row (one past the rows is "Create").
pub fn pick(
    text: &str,
    answered: Option<&str>,
    rows: &[TitleHit],
    create: bool,
    at: usize,
) -> Pick {
    if text.trim().is_empty() {
        Pick::Nothing
    } else if answered != Some(text) {
        Pick::Wait
    } else if let Some(hit) = rows.get(at) {
        Pick::Open(Choice::Page(hit.page.id))
    } else if create && at == rows.len() && offers_create(text, rows) {
        Pick::Open(Choice::Create(text.trim().to_owned()))
    } else {
        Pick::Nothing
    }
}

/// Whether to offer "Create": something typed and no title or alias equal to it.
pub fn offers_create(query: &str, hits: &[TitleHit]) -> bool {
    let wanted = query.trim().to_lowercase();
    let same = |text: &str| text.trim().to_lowercase() == wanted;
    !wanted.is_empty()
        && !hits
            .iter()
            .any(|hit| same(&hit.page.title) || hit.alias.as_deref().is_some_and(same))
}

/// The hits `keep` allows, in order.
pub(super) fn kept(hits: &[TitleHit], keep: &dyn Fn(&TitleHit) -> bool) -> Vec<TitleHit> {
    hits.iter().filter(|hit| keep(hit)).cloned().collect()
}

/// What a key pressed in a title search field did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyOutcome {
    /// Not a key the search uses.
    Ignored,
    /// Used; the caller stops the key here.
    Handled,
}

#[cfg(test)]
mod tests {
    use wa_api::{PageSummary, TitleHit};
    use wa_domain::{KindKey, PageId, Timestamp};

    use super::{Choice, Pick, Press, offers_create, pick, press};

    fn hit(seed: u8, title: &str, alias: Option<&str>) -> TitleHit {
        TitleHit {
            page: PageSummary {
                id: PageId::from_bytes([seed; 16]),
                title: title.to_owned(),
                kind: KindKey::new("character").unwrap(),
                status: None,
                synopsis: String::new(),
                words: 0,
                updated: Timestamp::from_millis(0),
            },
            alias: alias.map(str::to_owned),
            ranges: Vec::new(),
        }
    }

    #[test]
    fn create_is_offered_only_without_an_exact_match() {
        let hits = [hit(1, "Iris Vantongeren", Some("the Archivist"))];
        assert!(offers_create("iris", &hits), "partial title");
        assert!(!offers_create(" iris vantongeren ", &hits), "same title");
        assert!(!offers_create("The archivist", &hits), "same alias");
        assert!(!offers_create("  ", &hits), "nothing typed");
        assert!(offers_create("Ilse", &[]), "no hits");
    }

    #[test]
    fn enter_tries_again_after_a_failure() {
        assert_eq!(press(None, Some("Iris"), "Iris"), Press::AskAgain, "search");
        assert_eq!(press(None, None, "Iris"), Press::Decide, "choice forgotten");
        assert_eq!(press(Some("Iris"), None, "Iris"), Press::Ignore, "twice");
        assert_eq!(
            press(None, Some("Ilse"), "Iris"),
            Press::Decide,
            "other text"
        );
    }

    #[test]
    fn nothing_typed_does_nothing() {
        assert_eq!(pick("  ", None, &[], true, 0), Pick::Nothing);
    }

    #[test]
    fn enter_waits_until_the_reply_to_what_is_typed() {
        assert_eq!(
            pick("Iris", None, &[], true, 0),
            Pick::Wait,
            "nothing replied yet"
        );
    }

    #[test]
    fn old_hits_are_never_opened_or_offered_as_create() {
        let old = [hit(1, "Ilse Vantongeren", None)];
        assert_eq!(
            pick("Iris", Some("Ilse"), &old, true, 0),
            Pick::Wait,
            "old hits"
        );
        assert_eq!(
            pick("Ilse", Some("Ilsa"), &[], true, 0),
            Pick::Wait,
            "old empty hits"
        );
    }

    #[test]
    fn the_reply_opens_the_first_hit_or_the_row_moved_to() {
        let rows = [hit(1, "Iris Vantongeren", None), hit(2, "Iris Lamp", None)];
        assert_eq!(
            pick("Iris", Some("Iris"), &rows, true, 0),
            Pick::Open(Choice::Page(rows[0].page.id)),
            "first"
        );
        assert_eq!(
            pick("Iris", Some("Iris"), &rows, true, 1),
            Pick::Open(Choice::Page(rows[1].page.id)),
            "moved down"
        );
    }

    #[test]
    fn an_exact_match_opens_the_page_and_never_creates() {
        let rows = [hit(1, "Iris Vantongeren", None)];
        assert_eq!(
            pick("iris vantongeren", Some("iris vantongeren"), &rows, true, 0),
            Pick::Open(Choice::Page(rows[0].page.id)),
        );
        let aliased = [hit(2, "Iris Vantongeren", Some("the Archivist"))];
        assert_eq!(
            pick("The archivist", Some("The archivist"), &aliased, true, 1),
            Pick::Nothing,
            "create row is not offered for an alias match"
        );
    }

    #[test]
    fn no_match_offers_create_with_the_trimmed_title() {
        assert_eq!(
            pick("  Ilse  ", Some("  Ilse  "), &[], true, 0),
            Pick::Open(Choice::Create("Ilse".to_owned())),
        );
        assert_eq!(
            pick("Ilse", Some("Ilse"), &[], false, 0),
            Pick::Nothing,
            "not allowed"
        );
    }
}
