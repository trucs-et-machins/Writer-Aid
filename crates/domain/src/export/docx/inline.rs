//! One line of text as Word runs: `*italic*`, `**bold**`, XML escaping, TK dropped.

use super::text::escape;

/// What a delimiter switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Italic,
    Bold,
    Both,
}

/// A run of `*` or `_` that may open or close emphasis.
#[derive(Clone, Copy, Debug)]
struct Delim {
    start: usize,
    len: usize,
    mark: Mark,
    ch: char,
}

/// How the text of a run looks.
#[derive(Clone, Copy, Debug, Default)]
struct Look {
    italic: bool,
    bold: bool,
}

/// `line` as `<w:r>` runs: emphasis pairs become italic or bold (italic underlined when
/// `underline` is set); unpaired `*` and `_` stay as typed.
pub(super) fn runs(line: &str, underline: bool) -> String {
    let mut out = String::new();
    let mut look = Look::default();
    let mut from = 0;
    for delim in paired(&delimiters(line)) {
        push_run(
            &mut out,
            line.get(from..delim.start).unwrap_or_default(),
            look,
            underline,
        );
        match delim.mark {
            Mark::Italic => look.italic = !look.italic,
            Mark::Bold => look.bold = !look.bold,
            Mark::Both => (look.italic, look.bold) = (!look.italic, !look.bold),
        }
        from = delim.start + delim.len;
    }
    push_run(
        &mut out,
        line.get(from..).unwrap_or_default(),
        look,
        underline,
    );
    out
}

fn push_run(out: &mut String, text: &str, look: Look, underline: bool) {
    if text.is_empty() {
        return;
    }
    out.push_str("<w:r>");
    if look.italic || look.bold {
        out.push_str("<w:rPr>");
        if look.bold {
            out.push_str("<w:b/>");
        }
        out.push_str(match (look.italic, underline) {
            (true, false) => "<w:i/>",
            (true, true) => "<w:u w:val=\"single\"/>",
            (false, _) => "",
        });
        out.push_str("</w:rPr>");
    }
    out.push_str("<w:t xml:space=\"preserve\">");
    out.push_str(&escape(text));
    out.push_str("</w:t></w:r>");
}

/// Every run of one to three `*` or `_`; an `_` run inside a word is left out.
fn delimiters(line: &str) -> Vec<Delim> {
    let mut found = Vec::new();
    let mut chars = line.char_indices().peekable();
    let mut before: Option<char> = None;
    while let Some((start, ch)) = chars.next() {
        if ch != '*' && ch != '_' {
            before = Some(ch);
            continue;
        }
        let mut len = 1;
        while chars.next_if(|(_, next)| *next == ch).is_some() {
            len += 1;
        }
        let after = chars.peek().map(|(_, next)| *next);
        let inside_word =
            before.is_some_and(char::is_alphanumeric) && after.is_some_and(char::is_alphanumeric);
        let mark = match len {
            1 => Some(Mark::Italic),
            2 => Some(Mark::Bold),
            3 => Some(Mark::Both),
            _ => None,
        };
        if let Some(mark) = mark
            && !(ch == '_' && inside_word)
        {
            found.push(Delim {
                start,
                len,
                mark,
                ch,
            });
        }
        before = Some(ch);
    }
    found
}

/// The delimiters that open and close a pair, in order; the others are plain text.
fn paired(delims: &[Delim]) -> Vec<Delim> {
    let mut open: Vec<usize> = Vec::new();
    let mut used = vec![false; delims.len()];
    for (index, delim) in delims.iter().enumerate() {
        let opener = open.iter().rposition(|&at| {
            delims
                .get(at)
                .is_some_and(|other| other.mark == delim.mark && other.ch == delim.ch)
        });
        match opener {
            Some(position) => {
                let at = open.remove(position);
                open.truncate(position);
                for flag in [at, index] {
                    if let Some(flag) = used.get_mut(flag) {
                        *flag = true;
                    }
                }
            },
            None => open.push(index),
        }
    }
    delims
        .iter()
        .zip(used)
        .filter_map(|(delim, used)| used.then_some(*delim))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::runs;

    #[test]
    fn emphasis_becomes_real_italics_and_bold() {
        let xml = runs("a *b* __c__", false);
        assert!(
            xml.contains("<w:rPr><w:i/></w:rPr><w:t xml:space=\"preserve\">b<"),
            "{xml}"
        );
        assert!(
            xml.contains("<w:rPr><w:b/></w:rPr><w:t xml:space=\"preserve\">c<"),
            "{xml}"
        );
        assert!(
            !xml.contains('*') && !xml.contains('_'),
            "markers gone: {xml}"
        );
    }

    #[test]
    fn italics_can_be_underlined() {
        let xml = runs("_word_", true);
        assert!(xml.contains("<w:u w:val=\"single\"/>"), "{xml}");
        assert!(!xml.contains("<w:i/>"), "{xml}");
    }

    #[test]
    fn lone_markers_and_snake_case_stay() {
        assert!(runs("2 * 3 = 6", false).contains("2 * 3 = 6"), "unpaired");
        assert!(
            runs("snake_case_name", false).contains("snake_case_name"),
            "inside words"
        );
        assert!(!runs("*open", false).contains("<w:i/>"), "never closed");
    }
}
