//! One line of text as Word runs: emphasis, strikethrough, sizes and `TK` as real formatting.

use std::collections::BTreeSet;

use super::marks::{Switch, edges};
use super::text::escape;

/// Run size of `<big>` text, in half-points (the body is 12 pt).
const BIG: &str = "28";
/// Run size of `<small>` text, in half-points.
const SMALL: &str = "20";

/// A property a marker turns on or off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Flag {
    Italic,
    Bold,
    Strike,
    Highlight,
}

/// How every run of a paragraph starts.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Base {
    /// Italics shown underlined (the typewriter convention).
    pub(super) underline: bool,
    /// The whole paragraph bold (a heading inside a scene).
    pub(super) bold: bool,
}

/// How the text of a run looks.
#[derive(Clone, Debug, Default)]
struct Look {
    /// The properties on.
    on: BTreeSet<Flag>,
    /// Open size tags, innermost last: `true` for `<big>`.
    sizes: Vec<bool>,
}

impl Look {
    fn flip(&mut self, flag: Flag) {
        if !self.on.remove(&flag) {
            self.on.insert(flag);
        }
    }

    fn has(&self, flag: Flag) -> bool {
        self.on.contains(&flag)
    }

    fn switch(&mut self, switch: Switch) {
        match switch {
            Switch::Italic => self.flip(Flag::Italic),
            Switch::Bold => self.flip(Flag::Bold),
            Switch::Both => {
                self.flip(Flag::Italic);
                self.flip(Flag::Bold);
            },
            Switch::Strike => self.flip(Flag::Strike),
            Switch::Size { big, open: true } => self.sizes.push(big),
            Switch::Size { big, open: false } => {
                if let Some(at) = self.sizes.iter().rposition(|open| *open == big) {
                    self.sizes.remove(at);
                }
            },
            Switch::Highlight(true) => {
                self.on.insert(Flag::Highlight);
            },
            Switch::Highlight(false) => {
                self.on.remove(&Flag::Highlight);
            },
        }
    }

    /// The run properties, in the order the schema wants them.
    fn properties(&self, base: Base) -> String {
        let mut out = String::new();
        let italic = self.has(Flag::Italic);
        if self.has(Flag::Bold) || base.bold {
            out.push_str("<w:b/>");
        }
        if italic && !base.underline {
            out.push_str("<w:i/>");
        }
        if self.has(Flag::Strike) {
            out.push_str("<w:strike/>");
        }
        if let Some(&big) = self.sizes.last() {
            let size = if big { BIG } else { SMALL };
            out.extend(["<w:sz w:val=\"", size, "\"/><w:szCs w:val=\"", size, "\"/>"]);
        }
        if self.has(Flag::Highlight) {
            out.push_str("<w:highlight w:val=\"yellow\"/>");
        }
        if italic && base.underline {
            out.push_str("<w:u w:val=\"single\"/>");
        }
        out
    }
}

/// `line` as plain `<w:r>` runs, italics underlined when `underline` is set.
pub(super) fn runs(line: &str, underline: bool) -> String {
    styled(
        line,
        Base {
            underline,
            bold: false,
        },
    )
}

/// `line` as `<w:r>` runs: paired markers become formatting and leave the text, `TK` stays
/// highlighted, unpaired markers stay as typed.
pub(super) fn styled(line: &str, base: Base) -> String {
    let mut out = String::new();
    let mut look = Look::default();
    let mut from = 0;
    for edge in edges(line) {
        if edge.start >= from {
            push_run(&mut out, line.get(from..edge.start), &look, base);
        }
        look.switch(edge.switch);
        from = from.max(edge.end);
    }
    push_run(&mut out, line.get(from..), &look, base);
    out
}

fn push_run(out: &mut String, text: Option<&str>, look: &Look, base: Base) {
    let Some(text) = text.filter(|text| !text.is_empty()) else {
        return;
    };
    out.push_str("<w:r>");
    let properties = look.properties(base);
    if !properties.is_empty() {
        out.extend(["<w:rPr>", &properties, "</w:rPr>"]);
    }
    out.push_str("<w:t xml:space=\"preserve\">");
    out.push_str(&escape(text));
    out.push_str("</w:t></w:r>");
}

#[cfg(test)]
mod tests {
    use super::runs;

    const T: &str = "<w:t xml:space=\"preserve\">";

    #[test]
    fn emphasis_becomes_real_italics_and_bold() {
        let xml = runs("a *b* __c__ ***d***", false);
        assert!(
            xml.contains(&format!("<w:rPr><w:i/></w:rPr>{T}b<")),
            "{xml}"
        );
        assert!(
            xml.contains(&format!("<w:rPr><w:b/></w:rPr>{T}c<")),
            "{xml}"
        );
        assert!(xml.contains(&format!("<w:b/><w:i/></w:rPr>{T}d<")), "{xml}");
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
    fn strikethrough_is_struck() {
        let xml = runs("a ~~gone~~ b", false);
        assert!(
            xml.contains(&format!("<w:rPr><w:strike/></w:rPr>{T}gone<")),
            "{xml}"
        );
        assert!(!xml.contains('~'), "{xml}");
    }

    #[test]
    fn size_tags_become_run_sizes_and_nest() {
        let xml = runs("<big>Loud *and <small>soft*</small></big> plain", false);
        let big = "<w:sz w:val=\"28\"/><w:szCs w:val=\"28\"/>";
        let small = "<w:sz w:val=\"20\"/><w:szCs w:val=\"20\"/>";
        assert!(
            xml.contains(&format!("<w:rPr>{big}</w:rPr>{T}Loud <")),
            "{xml}"
        );
        assert!(
            xml.contains(&format!("<w:i/>{big}</w:rPr>{T}and <")),
            "{xml}"
        );
        assert!(
            xml.contains(&format!("<w:i/>{small}</w:rPr>{T}soft<")),
            "{xml}"
        );
        assert!(xml.contains(&format!("</w:r><w:r>{T} plain<")), "{xml}");
        assert!(
            !xml.contains("big&gt;") && !xml.contains("small&gt;"),
            "{xml}"
        );
        assert!(
            runs("a <big>b", false).contains("a &lt;big&gt;b"),
            "a lone tag stays"
        );
    }

    #[test]
    fn tk_stays_highlighted_without_a_stray_hyphen() {
        let xml = runs("A TK-coloured **TK** sky", false);
        let yellow = "<w:highlight w:val=\"yellow\"/>";
        assert!(
            xml.contains(&format!("<w:rPr>{yellow}</w:rPr>{T}TK<")),
            "{xml}"
        );
        assert!(xml.contains(&format!("{T}-coloured <")), "{xml}");
        assert!(
            xml.contains(&format!("<w:b/>{yellow}</w:rPr>{T}TK<")),
            "{xml}"
        );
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
