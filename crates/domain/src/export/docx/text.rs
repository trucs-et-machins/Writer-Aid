//! Text as Word wants it: XML-escaped, single-spaced.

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

/// `line` with single spaces: a dropped comment leaves two.
pub(super) fn single_spaces(line: &str) -> String {
    let words: Vec<&str> = line.split(' ').filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

#[cfg(test)]
mod tests {
    use super::{escape, single_spaces};

    #[test]
    fn text_is_escaped() {
        assert_eq!(
            escape("a<b & \"c\"\u{1}\td"),
            "a&lt;b &amp; &quot;c&quot; d",
            "escaped"
        );
    }

    #[test]
    fn spaces_are_single() {
        assert_eq!(single_spaces(" asked  the captain "), "asked the captain");
    }
}
