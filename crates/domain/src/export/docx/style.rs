//! The writer's details for a standard manuscript, and what the first page and header show.

use serde::{Deserialize, Serialize};

/// Typeface of a standard manuscript, always 12 pt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ManuscriptFont {
    /// Times New Roman, what most agents and editors expect today.
    #[default]
    Times,
    /// Courier New, the classic typewriter look.
    Courier,
}

impl ManuscriptFont {
    /// The font name Word looks for.
    pub const fn family(self) -> &'static str {
        match self {
            Self::Times => "Times New Roman",
            Self::Courier => "Courier New",
        }
    }
}

/// The writer's own details and choices for a standard manuscript (Shunn format).
///
/// Kept per device, in the device settings: the dialog that asks for them says so.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ManuscriptStyle {
    /// Legal name, top left of the first page.
    pub name: String,
    /// Address, email and phone, one per line, under the name.
    pub contact: String,
    /// The name under the title ("by …"); the legal name when empty.
    pub byline: String,
    /// Typeface.
    pub font: ManuscriptFont,
    /// Italics shown as underlining, the older convention some editors still ask for.
    pub underline_italics: bool,
}

impl ManuscriptStyle {
    /// The name under the title: the byline, else the legal name.
    pub fn shown_name(&self) -> &str {
        let byline = self.byline.trim();
        if byline.is_empty() {
            self.name.trim()
        } else {
            byline
        }
    }

    /// The running header before the page number: `Surname / KEYWORD / `.
    pub fn header(&self, title: &str) -> String {
        let keyword = keyword(title);
        match self.shown_name().split_whitespace().next_back() {
            Some(surname) => format!("{surname} / {keyword} / "),
            None => format!("{keyword} / "),
        }
    }
}

/// Small words a title keyword never is (English and French).
const SMALL_WORDS: [&str; 12] = [
    "a", "an", "the", "of", "and", "le", "la", "les", "un", "une", "des", "du",
];

/// The title's first word that is not a small word, in capitals ("UNTITLED" without one).
pub(super) fn keyword(title: &str) -> String {
    let words: Vec<String> = title
        .split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|word| {
            let after_elision = word.rsplit(['\'', '’']).next().unwrap_or(word);
            after_elision.to_owned()
        })
        .filter(|word| !word.is_empty())
        .collect();
    let picked = words
        .iter()
        .find(|word| !SMALL_WORDS.contains(&word.to_lowercase().as_str()))
        .or_else(|| words.first());
    picked.map_or_else(|| "UNTITLED".to_owned(), |word| word.to_uppercase())
}

/// The word count shown on the first page, rounded as Shunn's format asks: to the
/// nearest 100 below 17,500 words (short fiction), to the nearest 1,000 above.
pub(super) fn rounded_count(words: u32) -> String {
    let step = if words < 17_500 { 100 } else { 1_000 };
    let rounded = words.saturating_add(step / 2) / step * step;
    let rounded = if words > 0 { rounded.max(step) } else { 0 };
    format!("about {} words", thousands(rounded))
}

/// `n` with commas between thousands: 80,000.
fn thousands(n: u32) -> String {
    let digits = n.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{ManuscriptStyle, keyword, rounded_count};

    #[test]
    fn counts_round_like_shunn() {
        assert_eq!(rounded_count(0), "about 0 words", "empty");
        assert_eq!(rounded_count(12), "about 100 words", "never below one step");
        assert_eq!(rounded_count(4_449), "about 4,400 words", "down to the 100");
        assert_eq!(rounded_count(4_450), "about 4,500 words", "up to the 100");
        assert_eq!(rounded_count(17_499), "about 17,500 words", "short fiction");
        assert_eq!(
            rounded_count(80_499),
            "about 80,000 words",
            "novel, to the 1,000"
        );
        assert_eq!(rounded_count(123_500), "about 124,000 words", "commas");
    }

    #[test]
    fn the_keyword_skips_small_words() {
        assert_eq!(keyword("The Salt Road"), "SALT", "article");
        assert_eq!(keyword("L’Étranger"), "ÉTRANGER", "French elision");
        assert_eq!(keyword("The"), "THE", "only small words");
        assert_eq!(keyword("  "), "UNTITLED", "empty");
    }

    #[test]
    fn the_header_uses_the_byline_surname() {
        let mut style = ManuscriptStyle {
            name: "Ana María Ruiz".into(),
            ..ManuscriptStyle::default()
        };
        assert_eq!(
            style.header("The Salt Road"),
            "Ruiz / SALT / ",
            "legal name"
        );
        style.byline = "A. M. Stone".into();
        assert_eq!(style.header("Salt"), "Stone / SALT / ", "byline wins");
        assert_eq!(
            ManuscriptStyle::default().header("Salt"),
            "SALT / ",
            "no name"
        );
    }
}
