//! `word/document.xml`: the first page, then each part and chapter on a new page, then END.

use super::inline::runs;
use super::style::{ManuscriptStyle, rounded_count};
use super::text::{drop_tk, escape};
use crate::export::compile::Block;

const OPEN: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" "#,
    r#"xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><w:body>"#,
);

/// US Letter, one-inch margins; the first page has its own (empty) header.
const SECTION: &str = concat!(
    r#"<w:sectPr><w:headerReference w:type="default" r:id="rIdHeader"/>"#,
    r#"<w:headerReference w:type="first" r:id="rIdFirst"/>"#,
    r#"<w:pgSz w:w="12240" w:h="15840"/>"#,
    r#"<w:pgMar w:top="1440" w:right="1440" w:bottom="1440" w:left="1440" "#,
    r#"w:header="720" w:footer="720" w:gutter="0"/><w:titlePg/></w:sectPr>"#,
    "</w:body></w:document>",
);

/// The whole document for a manuscript titled `title` of `words` words.
pub(super) fn document(
    title: &str,
    words: u32,
    blocks: &[Block],
    style: &ManuscriptStyle,
) -> String {
    let mut xml = String::from(OPEN);
    first_page(&mut xml, title, words, style);
    let mut heading_seen = false;
    for block in blocks {
        match block {
            Block::Heading(1, _) => {},
            Block::Heading(_, text) => {
                heading_seen = true;
                paragraph(&mut xml, "WaChapter", &runs(text, style.underline_italics));
            },
            Block::Text(text) => {
                if !heading_seen {
                    heading_seen = true;
                    paragraph(&mut xml, "WaChapter", "");
                }
                text_paragraphs(&mut xml, text, style.underline_italics);
            },
            Block::SceneBreak => paragraph(&mut xml, "WaCentered", &runs("#", false)),
        }
    }
    paragraph(&mut xml, "WaCentered", &runs("END", false));
    xml.push_str(SECTION);
    xml
}

/// Name and count on the first line, the contact block under it, the title a third
/// down the page and the byline under it.
fn first_page(xml: &mut String, title: &str, words: u32, style: &ManuscriptStyle) {
    let count = escape(&rounded_count(words));
    let name = runs(style.name.trim(), false);
    paragraph(
        xml,
        "WaPlain",
        &format!("{name}<w:r><w:tab/><w:t>{count}</w:t></w:r>"),
    );
    for line in style
        .contact
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
    {
        paragraph(xml, "WaPlain", &runs(line, false));
    }
    paragraph(xml, "WaTitle", &runs(title, style.underline_italics));
    let byline = style.shown_name();
    if !byline.is_empty() {
        paragraph(xml, "WaCentered", &runs(&format!("by {byline}"), false));
    }
}

/// Each non-blank line of `text` as an indented paragraph; a Markdown rule is a scene
/// break, heading and quote marks are dropped.
fn text_paragraphs(xml: &mut String, text: &str, underline: bool) {
    for line in text.lines() {
        let line = drop_tk(line.trim());
        if line.is_empty() {
            continue;
        }
        if is_rule(&line) {
            paragraph(xml, "WaCentered", &runs("#", false));
            continue;
        }
        let line = line.trim_start_matches('#').trim_start();
        let line = line.strip_prefix('>').unwrap_or(line).trim_start();
        paragraph(xml, "Normal", &runs(line, underline));
    }
}

/// Whether `line` is a Markdown rule: three or more `-`, `*` or `_` and spaces, alone.
fn is_rule(line: &str) -> bool {
    let marks: Vec<char> = line.chars().filter(|c| *c != ' ').collect();
    marks.len() >= 3
        && marks
            .first()
            .is_some_and(|first| matches!(first, '-' | '*' | '_'))
        && marks.windows(2).all(|pair| pair.first() == pair.last())
}

fn paragraph(xml: &mut String, style: &str, runs: &str) {
    xml.push_str("<w:p><w:pPr><w:pStyle w:val=\"");
    xml.push_str(style);
    xml.push_str("\"/></w:pPr>");
    xml.push_str(runs);
    xml.push_str("</w:p>");
}

#[cfg(test)]
mod tests {
    use super::{document, is_rule};
    use crate::export::compile::Block;
    use crate::export::docx::ManuscriptStyle;

    fn style() -> ManuscriptStyle {
        ManuscriptStyle {
            name: "Ana Ruiz".into(),
            contact: "1 Salt Lane\n\nana@example.com".into(),
            ..ManuscriptStyle::default()
        }
    }

    #[test]
    fn rules_are_scene_breaks() {
        assert!(
            is_rule("* * *") && is_rule("---") && is_rule("___"),
            "rules"
        );
        assert!(
            !is_rule("--") && !is_rule("-*-") && !is_rule("**bold**"),
            "not rules"
        );
    }

    #[test]
    fn the_document_has_its_landmarks() {
        let blocks = [
            Block::Heading(1, "Salt".into()),
            Block::Heading(3, "Arrival".into()),
            Block::Text("One TK.\n\n> Two\n* * *\nThree".into()),
            Block::SceneBreak,
            Block::Text("Four".into()),
        ];
        let xml = document("Salt", 4_449, &blocks, &style());
        assert!(xml.contains("about 4,400 words"), "count");
        assert!(xml.contains(">ana@example.com<"), "contact");
        assert!(xml.contains(">by Ana Ruiz<"), "byline");
        assert_eq!(
            xml.matches("WaChapter").count(),
            1,
            "the book heading is the title"
        );
        assert_eq!(xml.matches(">#<").count(), 2, "scene breaks");
        assert!(
            xml.contains(">One.<") && xml.contains(">Two<"),
            "TK and quote marks gone"
        );
        assert!(xml.contains(">END<"), "END");
    }

    #[test]
    fn text_before_any_chapter_starts_a_new_page() {
        let xml = document("Salt", 1, &[Block::Text("Alone".into())], &style());
        assert_eq!(
            xml.matches("WaChapter").count(),
            1,
            "a page break before the text"
        );
    }
}
