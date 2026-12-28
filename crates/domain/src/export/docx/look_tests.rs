//! What Word shows of a manuscript: every run is read back from the file's XML with its look.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use serde_json::json;

use super::{ManuscriptFont, ManuscriptStyle, manuscript_docx};
use crate::ids::PageId;
use crate::page::Page;

/// A stretch of text and its look, such as `bold+italic`; empty when plain.
type Run = (String, String);

/// Run properties in the order the file writes them, and what they are called here.
const LOOKS: [(&str, &str); 6] = [
    ("<w:b/>", "bold"),
    ("<w:i/>", "italic"),
    ("<w:strike/>", "strike"),
    ("<w:sz w:val=\"28\"/>", "big"),
    ("<w:sz w:val=\"20\"/>", "small"),
    ("<w:highlight w:val=\"yellow\"/>", "yellow"),
];

/// The `.docx` of a book whose only chapter has `body`. Its entries are stored as they are.
fn docx(body: &str, font: ManuscriptFont) -> String {
    let book = PageId::from_bytes([1; 16]);
    let pages: BTreeMap<PageId, Page> = [(1, "book", None, ""), (2, "chapter", Some(book), body)]
        .into_iter()
        .map(|(number, kind, parent, body)| {
            let id = PageId::from_bytes([number; 16]);
            let page = json!({"id": id, "body": body, "meta": {"kind": kind, "title": "Salt",
                "parent": parent, "rank": "a1", "created": 0, "updated": 0}});
            (id, serde_json::from_value(page).unwrap())
        })
        .collect();
    let style = ManuscriptStyle {
        font,
        ..ManuscriptStyle::default()
    };
    String::from_utf8_lossy(&manuscript_docx(book, &pages, &style)).into_owned()
}

/// The text between `open` and `close` at each place `xml` has both.
fn between<'a>(xml: &'a str, open: &str, close: &str) -> Vec<&'a str> {
    xml.split(open)
        .skip(1)
        .filter_map(|rest| rest.split_once(close).map(|(inside, _)| inside))
        .collect()
}

/// The runs of one `<w:p>`; neighbours that look the same are one.
fn read_runs(paragraph: &str) -> Vec<Run> {
    let mut found: Vec<Run> = Vec::new();
    for run in between(paragraph, "<w:r>", "</w:r>") {
        let text: String = between(run, "<w:t xml:space=\"preserve\">", "</w:t>").concat();
        let text = text
            .replace("&lt;", "<")
            .replace("&gt;", ">")
            .replace("&quot;", "\"")
            .replace("&amp;", "&");
        let look = LOOKS.iter().filter(|(xml, _)| run.contains(xml));
        let look: Vec<&str> = look.map(|(_, name)| *name).collect();
        push(&mut found, &text, &look.join("+"));
    }
    found
}

fn push(runs: &mut Vec<Run>, text: &str, look: &str) {
    match runs.last_mut() {
        Some((before, same)) if same == look => before.push_str(text),
        _ => runs.push((text.to_owned(), look.to_owned())),
    }
}

/// The paragraphs of the chapter's text: after its heading, before `END`.
fn chapter(body: &str) -> Vec<Vec<Run>> {
    let file = docx(body, ManuscriptFont::Times);
    let paragraphs = between(&file, "<w:p>", "</w:p>");
    let heading = paragraphs.iter().position(|p| p.contains("\"WaChapter\""));
    let end = paragraphs.iter().position(|p| p.contains(">END<"));
    paragraphs[heading.unwrap() + 1..end.unwrap()]
        .iter()
        .map(|paragraph| read_runs(paragraph))
        .collect()
}

/// Lines as typed and as Word shows them: each stretch of text, then its look in braces.
const LINES: [(&str, &str); 7] = [
    (
        "<big>Loud <small>soft</small> loud</big> plain",
        "Loud {big}soft{small} loud{big} plain{}",
    ),
    (
        "<small>Low <big>high</big> low</small> plain",
        "Low {small}high{big} low{small} plain{}",
    ),
    (
        "é ~~one~~ two ~~three *four*~~ ~five~ ~~~six~~~",
        "é {}one{strike} two {}three {strike}four{italic+strike} ~five~ ~~~six~~~{}",
    ),
    (
        "a ***b* c** _d_ ~~e",
        "a {}b{bold+italic} c{bold} {}d{italic} ~~e{}",
    ),
    (
        "The *TK bridge* and TKO",
        "The {}TK{italic+yellow} bridge{italic} and TKO{}",
    ),
    ("## A *quiet* gate", "A {bold}quiet{bold+italic} gate{bold}"),
    ("> 2 * 3 < 7 & \"x\"", "2 * 3 < 7 & \"x\"{}"),
];

#[test]
fn every_word_keeps_its_own_look_and_no_other() {
    for (typed, shown) in LINES {
        let paragraphs: Vec<String> = chapter(typed)
            .iter()
            .map(|runs| {
                let runs = runs.iter().map(|(text, look)| format!("{text}{{{look}}}"));
                runs.collect()
            })
            .collect();
        assert_eq!(paragraphs, [shown], "{typed}");
    }
}

/// A few words and the marks around them: emphasis (0 to 3 stars), strike and size.
fn piece() -> impl Strategy<Value = (String, usize, bool, usize)> {
    (
        "[a-zé][a-zé&<,’ ]{0,8}[a-zé]",
        0..4_usize,
        any::<bool>(),
        0..3_usize,
    )
}

proptest! {
    #[test]
    fn marked_words_reach_word_whole_in_order_and_with_their_look(
        pieces in prop::collection::vec(piece(), 1..8),
    ) {
        let (mut line, mut expected) = (String::from("Then"), Vec::new());
        push(&mut expected, "Then", "");
        for (words, stars, struck, size) in pieces {
            let stars_text = "*".repeat(stars);
            let strike = if struck { "~~" } else { "" };
            let (open, close) = [("", ""), ("<big>", "</big>"), ("<small>", "</small>")][size];
            line.extend([" ", open, strike, &stars_text, &words, &stars_text, strike, close]);
            let look: Vec<&str> = [
                (stars >= 2).then_some("bold"),
                (stars % 2 == 1).then_some("italic"),
                struck.then_some("strike"),
                [None, Some("big"), Some("small")][size],
            ]
            .into_iter()
            .flatten()
            .collect();
            push(&mut expected, " ", "");
            push(&mut expected, &words, &look.join("+"));
        }
        prop_assert_eq!(chapter(&line), [expected]);
    }
}

#[test]
fn the_chosen_typeface_is_the_one_word_is_told_to_use() {
    for (font, name) in [
        (ManuscriptFont::Times, "Times New Roman"),
        (ManuscriptFont::Courier, "Courier New"),
    ] {
        let file = docx("Text.", font);
        for script in ["ascii", "hAnsi", "cs", "eastAsia"] {
            assert!(
                file.contains(&format!("w:{script}=\"{name}\"")),
                "{script}: {name}"
            );
        }
    }
}

#[test]
fn every_paragraph_style_used_is_defined_and_builds_on_the_default() {
    let body = "# One\n> Two\n- Three\n***\nFour";
    let file = docx(body, ManuscriptFont::Times);
    let styles: BTreeMap<&str, (bool, Vec<&str>)> = between(&file, "<w:style ", "</w:style>")
        .into_iter()
        .map(|style| {
            let based_on = between(style, "<w:basedOn w:val=\"", "\"/>");
            let default = style.contains("w:default=\"1\"");
            (between(style, "w:styleId=\"", "\"")[0], (default, based_on))
        })
        .collect();
    let defaults: Vec<&str> = styles
        .iter()
        .filter_map(|(id, (default, _))| default.then_some(*id))
        .collect();
    assert_eq!(defaults, ["Normal"], "one default");
    let used: BTreeSet<&str> = between(&file, "<w:pStyle w:val=\"", "\"/>")
        .into_iter()
        .collect();
    assert!(used.len() > 5, "several styles are in use: {used:?}");
    for id in used {
        let mut chain = vec![id];
        while let Some((_, based_on)) = chain.last().and_then(|last| styles.get(last)) {
            chain.extend(based_on);
            if based_on.is_empty() || chain.len() > styles.len() {
                break;
            }
        }
        assert_eq!(chain.last(), Some(&"Normal"), "{id} builds on {chain:?}");
    }
}

#[test]
fn a_count_of_17_500_words_is_the_first_rounded_to_the_thousand() {
    let count = |words: usize| {
        let file = docx(&"salt ".repeat(words), ManuscriptFont::Times);
        between(&file, "<w:t>about ", " words</w:t>")[0].to_owned()
    };
    assert_eq!(count(17_440), "17,400", "short fiction, to the hundred");
    assert_eq!(count(17_500), "18,000", "a longer work, to the thousand");
}
