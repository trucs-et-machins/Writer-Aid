//! A scene's text line by line: each Markdown block marker becomes its manuscript form.

use super::body::paragraph;
use super::inline::{Base, runs, styled};
use super::text::escape;

/// What a line of scene text is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line<'a> {
    /// `* * *`, `---`, `___` or a lone `#`: a scene break.
    Rule,
    /// `# Heading`: a bold line.
    Heading(&'a str),
    /// `> quote`: an indented block.
    Quote(&'a str),
    /// `- item`, `* item`, `+ item`: "•" and the text.
    Bullet(&'a str),
    /// `1. item`, `1) item`: the number and the text.
    Number(&'a str, &'a str),
    /// Anything else: an indented paragraph.
    Plain(&'a str),
}

/// Each non-blank line of `text` as a paragraph, without its Markdown markers.
pub(super) fn text_paragraphs(xml: &mut String, text: &str, underline: bool) {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        match classify(line) {
            Line::Rule => paragraph(xml, "WaCentered", &runs("#", false)),
            Line::Heading("") => {},
            Line::Heading(words) => {
                let base = Base {
                    underline,
                    bold: true,
                };
                paragraph(xml, "WaSubhead", &styled(words, base));
            },
            Line::Quote(words) => paragraph(xml, "WaQuote", &runs(words, underline)),
            Line::Bullet(words) => list_item(xml, "•", words, underline),
            Line::Number(number, words) => {
                list_item(xml, &format!("{number}."), words, underline);
            },
            Line::Plain(words) => paragraph(xml, "Normal", &runs(words, underline)),
        }
    }
}

/// A list line: its marker, a tab to the hanging indent, then the text.
fn list_item(xml: &mut String, marker: &str, text: &str, underline: bool) {
    let mut content = format!("<w:r><w:t>{}</w:t><w:tab/></w:r>", escape(marker));
    content.push_str(&runs(text, underline));
    paragraph(xml, "WaList", &content);
}

/// What `line` (trimmed, not empty) is, and its text without the marker.
pub(crate) fn classify(line: &str) -> Line<'_> {
    if is_rule(line) || line == "#" {
        return Line::Rule;
    }
    let hashes = line.len() - line.trim_start_matches('#').len();
    if (1..=6).contains(&hashes)
        && let Some(rest) = line.get(hashes..).and_then(after_space)
    {
        return Line::Heading(rest);
    }
    if line.starts_with('>') {
        return Line::Quote(line.trim_start_matches(['>', ' ']));
    }
    if let Some(rest) = line.strip_prefix(['-', '*', '+']).and_then(after_space) {
        return Line::Bullet(rest);
    }
    let digits = line.len() - line.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if (1..=9).contains(&digits)
        && let Some(rest) = line
            .get(digits..)
            .and_then(|rest| rest.strip_prefix(['.', ')']))
            .and_then(after_space)
        && let Some(number) = line.get(..digits)
    {
        return Line::Number(number, rest);
    }
    Line::Plain(line)
}

/// `rest` without the space that must start it; an empty `rest` is fine too.
fn after_space(rest: &str) -> Option<&str> {
    if rest.is_empty() {
        Some(rest)
    } else {
        rest.strip_prefix([' ', '\t']).map(str::trim_start)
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

#[cfg(test)]
mod tests {
    use super::{Line, classify, is_rule, text_paragraphs};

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
    fn every_block_marker_is_recognised() {
        assert_eq!(classify("## Night"), Line::Heading("Night"), "heading");
        assert_eq!(
            classify("#hashtag"),
            Line::Plain("#hashtag"),
            "not a heading"
        );
        assert_eq!(classify("> > Said"), Line::Quote("Said"), "nested quote");
        assert_eq!(classify("- Salt"), Line::Bullet("Salt"), "dash");
        assert_eq!(classify("* Salt"), Line::Bullet("Salt"), "star");
        assert_eq!(classify("*Salt*"), Line::Plain("*Salt*"), "italics");
        assert_eq!(classify("12) Salt"), Line::Number("12", "Salt"), "number");
        assert_eq!(
            classify("1999. A year"),
            Line::Number("1999", "A year"),
            "year"
        );
        assert_eq!(classify("3.5 miles"), Line::Plain("3.5 miles"), "decimal");
    }

    #[test]
    fn no_markdown_marker_reaches_the_file() {
        let mut xml = String::new();
        let text = "## Night *falls*\n> Quoted\n- One\n2. Two\n~~Struck~~ <big>Big</big>\n***";
        text_paragraphs(&mut xml, text, false);
        for style in ["WaSubhead", "WaQuote", "WaList", "WaCentered"] {
            assert!(xml.contains(style), "{style}: {xml}");
        }
        assert!(
            xml.contains("<w:b/><w:i/></w:rPr><w:t xml:space=\"preserve\">falls<"),
            "{xml}"
        );
        assert!(
            xml.contains("<w:t>•</w:t><w:tab/>") && xml.contains("<w:t>2.</w:t>"),
            "{xml}"
        );
        let text_only: String = xml
            .split('<')
            .filter_map(|part| part.split_once('>').map(|(_, shown)| shown))
            .collect();
        for marker in ["##", "> ", "- ", "~~", "&lt;", "*"] {
            assert!(!text_only.contains(marker), "{marker} left in {text_only}");
        }
    }

    #[test]
    fn a_hash_needs_a_space_to_be_a_heading() {
        assert_eq!(
            classify("#1 bestseller"),
            Line::Plain("#1 bestseller"),
            "digit"
        );
        assert_eq!(classify("#"), Line::Rule, "lone hash is a scene break");
    }

    #[test]
    fn triple_markers_close_bold_and_italic() {
        let mut xml = String::new();
        text_paragraphs(&mut xml, "**bold *italic***", false);
        assert!(!xml.contains('*'), "{xml}");
        assert!(
            xml.contains("<w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">bold <"),
            "{xml}"
        );
        assert!(
            xml.contains("<w:b/><w:i/></w:rPr><w:t xml:space=\"preserve\">italic<"),
            "{xml}"
        );
    }

    #[test]
    fn deliberate_spaces_survive() {
        let mut xml = String::new();
        text_paragraphs(&mut xml, "Roses    are red", false);
        assert!(xml.contains("Roses    are red"), "{xml}");
    }

    #[test]
    fn an_unclosed_half_run_keeps_its_markers() {
        let mut xml = String::new();
        text_paragraphs(&mut xml, "***a** b", false);
        assert!(xml.contains("***a** b"), "{xml}");
    }
}
