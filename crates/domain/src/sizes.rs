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

/// One paired size tag on a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SizeTag {
    /// Byte offset of the `<`.
    pub start: usize,
    /// Byte offset just past the `>`.
    pub end: usize,
    /// `<big>` rather than `<small>`.
    pub big: bool,
    /// An opening tag rather than a closing one.
    pub open: bool,
}

/// One line without its paired size tags.
fn strip_line(line: &str) -> String {
    let cuts = size_tags(line);
    if cuts.is_empty() {
        return line.to_owned();
    }
    let mut out = String::with_capacity(line.len());
    let mut from = 0;
    for tag in cuts {
        out.push_str(line.get(from..tag.start).unwrap_or_default());
        from = tag.end;
    }
    out.push_str(line.get(from..).unwrap_or_default());
    out
}

/// Every paired opening and closing size tag on `line`, in order.
pub(crate) fn size_tags(line: &str) -> Vec<SizeTag> {
    let mut cuts = Vec::new();
    for name in SIZES {
        let big = name == "big";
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
                cuts.push(SizeTag {
                    start,
                    end: after,
                    big,
                    open: true,
                });
                cuts.push(SizeTag {
                    start: at,
                    end: at + close.len(),
                    big,
                    open: false,
                });
            }
        }
    }
    cuts.sort_unstable_by_key(|tag| tag.start);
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
