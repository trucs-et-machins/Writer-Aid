//! The words of a passage as shown, without Markdown marks, and the names that make two equal.

use core::ops::Range;
use std::collections::BTreeMap;

use unicode_normalization::UnicodeNormalization as _;
use unicode_segmentation::UnicodeSegmentation;

use super::Style;
use crate::export::docx::marks::{Switch, edges};

/// A word or a punctuation mark with the blank space after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Token {
    /// As shown.
    pub(super) text: String,
    /// How it looks, sorted.
    pub(super) styles: Vec<Style>,
    /// Equal for tokens that read the same: words and look.
    pub(super) name: u32,
    /// Equal for the same word whatever its look; `None` for punctuation.
    pub(super) word: Option<u32>,
}

impl Token {
    /// The end of a paragraph inside a passage made of two; equal to no word.
    pub(super) fn line_break() -> Self {
        Self {
            text: "\n".to_owned(),
            styles: Vec::new(),
            name: u32::MAX,
            word: None,
        }
    }
}

/// Numbers handed out to words and passages: equal things get equal numbers.
#[derive(Debug, Default)]
pub(super) struct Names {
    words: BTreeMap<String, u32>,
    looks: BTreeMap<(u32, Vec<Style>), u32>,
    passages: BTreeMap<(u8, Vec<u32>), u32>,
}

/// The number of `key`, a new one if it was not seen before.
fn number<K: Ord>(known: &mut BTreeMap<K, u32>, key: K) -> u32 {
    let next = u32::try_from(known.len()).unwrap_or(u32::MAX);
    *known.entry(key).or_insert(next)
}

impl Names {
    /// The number of a passage with this kind and these words.
    pub(super) fn passage(&mut self, kind: u8, tokens: &[Token]) -> u32 {
        let names = tokens.iter().map(|token| token.name).collect();
        number(&mut self.passages, (kind, names))
    }

    fn token(&mut self, text: String, styles: Vec<Style>) -> Token {
        let word = number(&mut self.words, plain(&text));
        let name = number(&mut self.looks, (word, styles.clone()));
        let is_word = text.chars().any(char::is_alphanumeric);
        Token {
            text,
            styles,
            name,
            word: is_word.then_some(word),
        }
    }
}

/// `text` without what typing habits change and reading does not: the space after it, the
/// style of quote marks and apostrophes, three dots or one ellipsis, an accent as a character
/// of its own.
fn plain(text: &str) -> String {
    let same = |c: char| match c {
        '\u{2019}' | '\u{2018}' => '\'',
        '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{AB}' | '\u{BB}' => '"',
        other => other,
    };
    let text: String = text.trim_end().nfc().map(same).collect();
    if text.starts_with(DOTS) {
        return text.replace('\u{2026}', "...");
    }
    text
}

/// Text shown in place of some bytes of a passage: a link's words.
pub(super) type Shown = (Range<usize>, String);

/// The tokens of `text`; `links` say what their bytes show, `notes` where comments stand,
/// marks included.
pub(super) fn tokens(
    text: &str,
    links: &[Shown],
    notes: &[Range<usize>],
    names: &mut Names,
) -> Vec<Token> {
    let mut out: Vec<(String, Vec<Style>)> = Vec::new();
    for (part, styles) in stretches(text, links, notes) {
        for piece in part.split_word_bounds() {
            push(&mut out, piece, &styles);
        }
    }
    out.into_iter()
        .map(|(piece, styles)| names.token(piece, styles))
        .collect()
}

/// What a row of dots is typed with.
const DOTS: [char; 2] = ['.', '\u{2026}'];

/// Adds a piece of text: blank space goes to the word before it, dots in a row stay together.
fn push(out: &mut Vec<(String, Vec<Style>)>, piece: &str, styles: &[Style]) {
    let blank = piece.chars().all(char::is_whitespace);
    match out.last_mut() {
        Some((last, _)) if blank => last.push_str(piece),
        None if blank => {},
        Some((last, look))
            if piece == "."
                && last.ends_with(DOTS)
                && last.starts_with(DOTS)
                && look.as_slice() == styles =>
        {
            last.push('.');
        },
        _ => out.push((piece.to_owned(), styles.to_vec())),
    }
}

/// The text shown, in stretches of one look: a word next to a link reads as one with it.
fn stretches(text: &str, links: &[Shown], notes: &[Range<usize>]) -> Vec<(String, Vec<Style>)> {
    let mut cuts: Vec<(Range<usize>, Cut)> = edges(&masked(text, links))
        .into_iter()
        .map(|edge| (edge.start..edge.end, Cut::Look(edge.switch)))
        .collect();
    cuts.extend(links.iter().map(|(range, _)| (range.clone(), Cut::Link)));
    for note in notes {
        cuts.push((note.start..note.start + 2, Cut::Note(true)));
        cuts.push((note.end - 2..note.end, Cut::Note(false)));
    }
    cuts.sort_by_key(|(range, _)| (range.start, range.end));
    let mut look = Look::default();
    let mut out: Vec<(String, Vec<Style>)> = Vec::new();
    let mut show = |part: &str, now: &Look| match out.last_mut() {
        Some((last, styles)) if now.is(styles) => last.push_str(part),
        _ => out.push((part.to_owned(), now.styles())),
    };
    let mut words = links.iter().map(|(_, words)| words.as_str());
    let mut from = 0;
    for (range, cut) in cuts {
        if range.start > from {
            show(text.get(from..range.start).unwrap_or_default(), &look);
        }
        match cut {
            Cut::Link => show(words.next().unwrap_or_default(), &look),
            Cut::Note(open) => look.set(Style::Note, open),
            Cut::Look(switch) => look.switch(switch),
        }
        from = from.max(range.end);
    }
    if from < text.len() {
        show(text.get(from..).unwrap_or_default(), &look);
    }
    out
}

/// `text` with every link blotted out, so that nothing inside one is read as a mark.
fn masked(text: &str, links: &[Shown]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    for (range, _) in links {
        out.push_str(text.get(from..range.start).unwrap_or_default());
        out.extend(core::iter::repeat_n('x', range.len()));
        from = range.end;
    }
    out.push_str(text.get(from..).unwrap_or_default());
    out
}

/// A place in a passage where something starts, ends or stands.
enum Cut {
    /// A mark that changes the look.
    Look(Switch),
    /// A comment opens (`true`) or closes.
    Note(bool),
    /// The next link.
    Link,
}

/// The look at one point of a passage.
#[derive(Default)]
struct Look {
    /// How many marks of each style are open; none is left out.
    on: BTreeMap<Style, usize>,
}

impl Look {
    fn styles(&self) -> Vec<Style> {
        self.on.keys().copied().collect()
    }

    fn is(&self, styles: &[Style]) -> bool {
        self.on.keys().eq(styles)
    }

    fn set(&mut self, style: Style, on: bool) {
        let open = self.on.remove(&style).unwrap_or(0);
        let open = if on { open + 1 } else { open.saturating_sub(1) };
        if open > 0 {
            self.on.insert(style, open);
        }
    }

    fn flip(&mut self, style: Style) {
        self.set(style, !self.on.contains_key(&style));
    }

    fn switch(&mut self, switch: Switch) {
        match switch {
            Switch::Italic => self.flip(Style::Italic),
            Switch::Bold => self.flip(Style::Bold),
            Switch::Both => {
                self.flip(Style::Italic);
                self.flip(Style::Bold);
            },
            Switch::Strike => self.flip(Style::Strike),
            Switch::Size { big: true, open } => self.set(Style::Big, open),
            Switch::Size { big: false, open } => self.set(Style::Small, open),
            Switch::Highlight(_) => {},
        }
    }
}
