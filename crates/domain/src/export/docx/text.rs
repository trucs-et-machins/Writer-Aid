//! Text as Word wants it: XML-escaped, without `TK` placeholders.

use crate::markers::is_whole_word;

/// `text` safe inside an XML element or attribute: `& < > "` escaped, tabs as spaces, and
/// the characters XML 1.0 forbids left out.
pub(super) fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\t' => out.push(' '),
            '\u{0}'..='\u{1f}' | '\u{fffe}' | '\u{ffff}' => {},
            _ => out.push(ch),
        }
    }
    out
}

/// `line` without its `TK` placeholders and with single spaces (a dropped comment leaves
/// two); no space before punctuation where a `TK` was.
pub(super) fn drop_tk(line: &str) -> String {
    let marks: Vec<usize> = line
        .match_indices("TK")
        .map(|(at, _)| at)
        .filter(|at| is_whole_word(line, *at))
        .collect();
    let single = |text: &str| {
        let words: Vec<&str> = text.split(' ').filter(|word| !word.is_empty()).collect();
        words.join(" ")
    };
    if marks.is_empty() {
        return single(line);
    }
    let mut kept = String::with_capacity(line.len());
    let mut from = 0;
    for at in marks {
        kept.push_str(line.get(from..at).unwrap_or_default());
        from = at + 2;
    }
    kept.push_str(line.get(from..).unwrap_or_default());
    let mut out = single(&kept);
    for mark in [" ,", " .", " ;", " :", " !", " ?", " )"] {
        out = out.replace(mark, mark.trim_start());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{drop_tk, escape};

    #[test]
    fn text_is_escaped() {
        assert_eq!(
            escape("a<b & \"c\"\u{1}\td"),
            "a&lt;b &amp; &quot;c&quot; d",
            "escaped"
        );
    }

    #[test]
    fn tk_is_dropped() {
        assert_eq!(
            drop_tk("She reached TK at dusk."),
            "She reached at dusk.",
            "middle"
        );
        assert_eq!(
            drop_tk("She asked, TK."),
            "She asked,.",
            "before a full stop"
        );
        assert_eq!(
            drop_tk("TKO and ATK stay"),
            "TKO and ATK stay",
            "whole words only"
        );
        assert_eq!(
            drop_tk("asked  the captain"),
            "asked the captain",
            "single spaces"
        );
    }
}
