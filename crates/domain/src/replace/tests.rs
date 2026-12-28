//! Which places count, what stands there afterwards, and that markup survives any of it.

use proptest::prelude::*;

use super::{
    Doubt, Edit, Finder, Hint, Hit, Match, fit, hint, moved_to, replace_hits, reversed, usable,
};
use crate::ids::PageId;
use crate::links::find_links;
use crate::markers::{loose_ends, strip_comments};

const ID: &str = "0123456789abcdefghjkmnpqrs";

/// Whole words, any capitals.
const WHOLE: Match = Match {
    whole_words: true,
    same_case: false,
};
/// Parts of words too, any capitals.
const PARTS: Match = Match {
    whole_words: false,
    same_case: false,
};

fn hits(words: &str, text: &str) -> Vec<Hit> {
    Finder::new(words, WHOLE).unwrap().hits(text)
}

/// The places found, each with its doubt.
fn found(words: &str, text: &str) -> Vec<(String, Option<Doubt>)> {
    hits(words, text)
        .into_iter()
        .map(|hit| (text.get(hit.at).unwrap().to_owned(), hit.doubt))
        .collect()
}

/// `text` with every hit replaced, doubtful ones too; the page "Iris" exists.
fn all(finder: &Finder, words: &str, with: &str, text: &str) -> Option<String> {
    let edits: Vec<Edit> = finder
        .hits(text)
        .into_iter()
        .map(|hit| Edit {
            text: fit(text.get(hit.at.clone()).unwrap(), words, with),
            at: hit.at,
        })
        .collect();
    let page = |title: &str| (title == "Iris").then(|| PageId::parse(ID).unwrap());
    replace_hits(text, &edits, page).map(|edited| edited.text)
}

fn replaced(words: &str, with: &str, text: &str) -> String {
    all(&Finder::new(words, WHOLE).unwrap(), words, with, text).unwrap()
}

#[test]
fn possessives_and_elisions_count_as_the_word() {
    let text = "Iris's coat, Iris’s hat, d'Iris, qu’Iris, ‘Iris’, Iris’d gone, _Iris_.";
    assert_eq!(found("Iris", text), vec![("Iris".to_owned(), None); 7]);
    assert_eq!(
        replaced("Iris", "Maeve", "Iris’s coat, d’Iris, *Iris*"),
        "Maeve’s coat, d’Maeve, *Maeve*"
    );
}

#[test]
fn parts_of_words_are_left_out_and_compounds_are_doubted() {
    let none: [(&str, &str); 5] = [
        ("Iris", "Irises and Osiris"),
        ("Don", "Don’t"),
        ("can", "can't"),
        ("cafe", "cafe\u{301} and café"),
        ("Eloise", "Éloïse"),
    ];
    for (words, text) in none {
        assert_eq!(found(words, text), vec![], "{words}");
    }
    let compound = |word: &str| vec![(word.to_owned(), Some(Doubt::Compound))];
    assert_eq!(found("Vane", "Vane-Tempest"), compound("Vane"));
    assert_eq!(found("Paul", "Jean‑Paul"), compound("Paul"));
    assert_eq!(found("Neill", "O’Neill"), compound("Neill"));
}

#[test]
fn accents_spaces_and_apostrophes_match_however_they_are_stored() {
    assert_eq!(hits("Zoé", "Zoe\u{301} et Zoé").len(), 2);
    assert_eq!(hits("Zoe\u{301}", "Zoé").len(), 1);
    assert_eq!(
        hits("M. Vane", "M.\u{a0}Vane, M.\u{202f}Vane, M.  Vane").len(),
        3
    );
    assert_eq!(hits("l'Archive", "l’Archive").len(), 1);
    assert_eq!(hits("l’Archive", "l'Archive").len(), 1);
    assert_eq!(hits("M. Vane", "M.\nVane"), vec![], "not across lines");
    assert_eq!(
        hits(" Iris ", "Iris,").len(),
        1,
        "typed spaces around do not count"
    );
    assert!(Finder::new(" \u{a0}", WHOLE).is_none(), "blank");
}

#[test]
fn capitals_are_kept() {
    let text = "Lamp, lamp, LAMP";
    assert_eq!(
        replaced("lamp", "lantern", text),
        "Lantern, lantern, LANTERN"
    );
    assert_eq!(fit("Iris", "Iris", "de Vries"), "de Vries", "as written");
    assert_eq!(fit("iris", "Iris", "Maeve"), "maeve");
    assert_eq!(fit("Iris", "IRIS", "MAEVE"), "Maeve");
    assert_eq!(fit("élan", "élan", "Élan"), "Élan");
    let doubts: Vec<_> = found("Iris", "Iris, iris, IRIS")
        .into_iter()
        .map(|it| it.1)
        .collect();
    assert_eq!(doubts, [None, Some(Doubt::Lowercase), None], "the flower");
    let exact = Finder::new(
        "Iris",
        Match {
            same_case: true,
            ..WHOLE
        },
    )
    .unwrap();
    assert_eq!(exact.hits("Iris, iris, IRIS").len(), 1);
}

#[test]
fn parts_of_words_when_asked() {
    let parts = Finder::new("ris", PARTS).unwrap();
    assert_eq!(parts.hits("Iris, risk").len(), 2);
    let cafe = Finder::new("cafe", PARTS).unwrap();
    assert_eq!(
        cafe.hits("cafe\u{301}s, cafés"),
        vec![],
        "never half a letter"
    );
}

#[test]
fn links_keep_their_target_and_show_the_new_words() {
    let by_id = format!("[[@{ID}|Iris]] and [[@{ID}]]");
    assert_eq!(
        replaced("Iris", "Maeve", &by_id),
        format!("[[@{ID}|Maeve]] and [[@{ID}]]")
    );
    assert_eq!(
        replaced("Iris", "Maeve", "[[Iris]], [[Iris|Iris herself]]"),
        format!("[[@{ID}|Maeve]], [[Iris|Maeve herself]]")
    );
    assert_eq!(
        replaced("Iris", "Maeve", "[[Iris Vane]]."),
        "[[Iris Vane|Maeve Vane]].",
        "leads nowhere yet: its title stays"
    );
    assert_eq!(hits("Iris", &format!("[[@{ID}| ]] [[Iris| ]]")), vec![]);
}

#[test]
fn a_link_left_with_nothing_to_show_goes_whole() {
    let text =
        format!("Then [[@{ID}|Iris]] ran, [[Iris]], [[Mira|<big>Iris</big>]], [[Iris|Iris V]].");
    assert_eq!(replaced("Iris", "", &text), "Then  ran, , , [[Iris| V]].");
}

#[test]
fn words_already_replaced_are_known() {
    let iris = Finder::new("Iris", WHOLE).unwrap();
    let new = |text: &str| {
        let hits = iris.hits(text);
        hits.iter()
            .map(|hit| iris.is_new(text, &hit.at, "Iris Vane"))
            .collect::<Vec<_>>()
    };
    assert_eq!(new("Iris Vane saw Iris"), [true, false]);
    assert!(!iris.is_new("IRIS", &(0..4), "Iris"), "capitals only");
}

#[test]
fn edits_lead_back() {
    let edits = [(5..9, 5), (20..24, 0)];
    let back = reversed(&edits);
    assert_eq!(back, [(5..10, 4), (21..21, 4)]);
    assert_eq!(moved_to(&back, &(11..14)), 10..13);
}

#[test]
fn markup_and_addresses_are_never_touched() {
    assert_eq!(replaced("big", "huge", "<big>big</big>"), "<big>huge</big>");
    let address = "(https://iris.example/iris) www.iris.example Iris";
    assert_eq!(hits("iris", address).len(), 1);
    let places = "http://a.example/(x)/Iris iris@example.com ![Iris](img/Iris.png)";
    assert_eq!(
        hits("Iris", places).len(),
        1,
        "only the words of the picture"
    );
    assert_eq!(
        replaced("Iris", "Maeve", "%%Iris%% %%Iris"),
        "%%Maeve%% %%Maeve"
    );
}

#[test]
fn a_result_that_would_break_markup_is_refused() {
    let any = Finder::new("x", PARTS).unwrap();
    assert_eq!(all(&any, "x", "100%", "x% done"), None, "opens a comment");
    assert_eq!(all(&any, "x", "", "%x% done"), None, "opens a comment");
    assert_eq!(all(&any, "x", "", "[x[Iris]]"), None, "makes a link");
    assert_eq!(all(&any, "x", "<big>", "x a</big>"), None, "makes a tag");
    for with in ["a|b", "[a", "b]", "%%", "a\nb", "\u{0}"] {
        assert!(!usable(with), "{with:?}");
    }
    assert!(usable("50 % d’«\u{a0}Zoé\u{a0}»") && usable(""));
}

#[test]
fn what_may_read_wrong_is_said() {
    assert_eq!(hint("la main d’", "Iris", "Maeve", ""), Some(Hint::Elision));
    assert_eq!(hint("d’", "Iris", "Élise", ""), None);
    assert_eq!(hint("d’", "Iris", "Hélène", ""), None);
    assert_eq!(
        hint("la main de ", "Maeve", "Iris", ""),
        Some(Hint::Elision)
    );
    assert_eq!(hint("told me ", "Maeve", "Iris", ""), None);
    assert_eq!(hint("", "Iris", "Maeve", "’ coat"), Some(Hint::Possessive));
    assert_eq!(hint("", "Iris", "Maeve", "’s coat"), None);
}

#[test]
fn passages_are_followed() {
    let edits = [(5..9, 5), (20..24, 1)];
    assert_eq!(moved_to(&edits, &(0..4)), 0..4);
    assert_eq!(moved_to(&edits, &(5..9)), 5..10);
    assert_eq!(moved_to(&edits, &(6..8)), 5..10, "cut by an edit");
    assert_eq!(moved_to(&edits, &(10..30)), 11..28);
}

proptest! {
    /// Whatever the text: links lead where they led, comments and TK stay, and the rest of the
    /// text is the same byte for byte.
    #[test]
    fn replacing_never_breaks_a_page(
        parts in prop::collection::vec(prop::sample::select(vec![
            "Iris", "iris", " ", "%", "%%", "[", "[[", "]]", "|", "Iris]]", "’", "s", "-", "\n",
            "<big>", "</big>", "TK", "\u{301}", "\u{a0}", "é", "@", "https://", "[[Iris]]",
            "[[@0123456789abcdefghjkmnpqrs|Iris]]", "*", "x",
        ]), 0..24),
        with in prop::sample::select(vec!["Maeve", "", "%", "<big>", "a’b", "é", "I r i s"]),
        whole in any::<bool>(),
        words in prop::sample::select(vec!["Iris", "x", "s", "%", "<", "é"]),
    ) {
        let text = parts.concat();
        let finder = Finder::new(words, if whole { WHOLE } else { PARTS }).unwrap();
        let hits = finder.hits(&text);
        prop_assert!(hits.iter().zip(hits.iter().skip(1)).all(|(a, b)| a.at.end <= b.at.start));
        let Some(new) = all(&finder, words, with, &text) else {
            return Ok(());
        };
        if with.is_empty() {
            prop_assert!(find_links(&new).len() <= find_links(&text).len());
        } else {
            prop_assert_eq!(find_links(&new).len(), find_links(&text).len());
        }
        let comments = |body: &str| loose_ends(body).iter().filter(|it| {
            it.kind == crate::markers::LooseEndKind::Comment
        }).count();
        prop_assert_eq!(comments(&new), comments(&text));
        if hits.is_empty() {
            prop_assert_eq!(new, text);
        } else if comments(&text) == 0 {
            prop_assert_eq!(strip_comments(&new), new);
        }
    }
}
