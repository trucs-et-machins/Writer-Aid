//! Text size within the text: `<big>…</big>` and `<small>…</small>` (ADR 0021).
//!
//! Plain inline HTML, so every Markdown tool shows the size and older versions show the tags
//! as text. A tag pairs with the first unused closing tag of its name later on the same line;
//! a lone tag is plain text. The editor (`editor/src/format/sizes.ts`) pairs them the same way.

/// The size tag names, as written between `<` and `>`.
const SIZES: [&str; 2] = ["big", "small"];

/// `text` without its paired size tags; the text between them stays.
pub fn strip_sizes(text: &str) -> String {
    text.split_inclusive('\n').map(strip_line).collect()
}

/// One line without its paired size tags.
fn strip_line(line: &str) -> String {
    let mut cuts = tag_spans(line);
    if cuts.is_empty() {
        return line.to_owned();
    }
    cuts.sort_unstable();
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    for (start, end) in cuts {
        out.push_str(line.get(from..start).unwrap_or_default());
        from = end;
    }
    out.push_str(line.get(from..).unwrap_or_default());
    out
}

/// Byte ranges of every paired opening and closing size tag on `line`.
fn tag_spans(line: &str) -> Vec<(usize, usize)> {
    let mut cuts = Vec::new();
    for name in SIZES {
        let open = format!("<{name}>");
        let close = format!("</{name}>");
        let mut used: Vec<usize> = Vec::new();
        for (start, _) in line.match_indices(&open) {
            let after = start + open.len();
            let found = line
                .match_indices(&close)
                .map(|(at, _)| at)
                .find(|at| *at >= after && !used.contains(at));
            if let Some(at) = found {
                used.push(at);
                cuts.push((start, after));
                cuts.push((at, at + close.len()));
            }
        }
    }
    cuts
}

#[cfg(test)]
mod tests {
    use super::strip_sizes;

    #[test]
    fn paired_tags_go_and_the_text_stays() {
        assert_eq!(
            strip_sizes("A <big>loud</big> and <small>quiet</small> word."),
            "A loud and quiet word."
        );
        assert_eq!(
            strip_sizes("<small>b <big>c</big></small>"),
            "b c",
            "nested"
        );
    }

    #[test]
    fn lone_tags_and_other_lines_stay() {
        assert_eq!(strip_sizes("a <big>b"), "a <big>b", "never closed");
        assert_eq!(
            strip_sizes("<big>a\nb</big>"),
            "<big>a\nb</big>",
            "not across lines"
        );
        assert_eq!(
            strip_sizes("x </small> <small>"),
            "x </small> <small>",
            "closed before"
        );
        assert_eq!(strip_sizes("Plain\n\ntext.\n"), "Plain\n\ntext.\n");
    }

    #[test]
    fn multibyte_text_is_kept() {
        assert_eq!(strip_sizes("« <big>Vite</big> » — é"), "« Vite » — é");
    }
}
