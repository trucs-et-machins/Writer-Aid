//! The question asked for each sheet field, in English or French.
//!
//! The built-in fields have their own wording; any other field gets a plain fallback built
//! from its label. The language follows the edit lens setting (Settings › Writing): English,
//! French, or guessed from the page's own words when it is on Auto.

use wa_api::LensLanguage;

/// The language the questions are asked in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    /// English.
    English,
    /// French.
    French,
}

/// How much of the page the guess reads.
const SAMPLE: usize = 20_000;

/// Common words found in English but not in French.
const ENGLISH: &[&str] = &[
    "the", "and", "of", "to", "is", "was", "with", "she", "he", "they", "her", "his", "that", "it",
    "in", "for", "what", "who", "their", "but",
];

/// Common words found in French but not in English.
const FRENCH: &[&str] = &[
    "le", "la", "les", "et", "est", "une", "des", "du", "elle", "il", "dans", "qui", "pour",
    "avec", "pas", "ses", "mais", "au", "aux",
];

/// The questions' language: the edit lens setting, or on Auto a guess from `sample`.
pub fn language(setting: LensLanguage, sample: &str) -> Lang {
    match setting {
        LensLanguage::English => Lang::English,
        LensLanguage::French => Lang::French,
        LensLanguage::Auto => guess(sample),
    }
}

/// French when more of its common words appear than English ones; ties are English.
pub fn guess(sample: &str) -> Lang {
    let cut: String = sample.chars().take(SAMPLE).collect();
    let (mut english, mut french) = (0_u32, 0_u32);
    for word in cut.split(|c: char| !c.is_alphabetic()) {
        let word = word.to_lowercase();
        if ENGLISH.contains(&word.as_str()) {
            english += 1;
        } else if FRENCH.contains(&word.as_str()) {
            french += 1;
        }
    }
    if french > english {
        Lang::French
    } else {
        Lang::English
    }
}

/// The question for field `key` (labelled `label`) of the page called `name`.
pub fn prompt(key: &str, label: &str, name: &str, lang: Lang) -> String {
    match known(key, lang) {
        Some(pattern) => pattern.replace("%n", name),
        None => fallback(label, name, lang),
    }
}

/// The wording of a built-in field, with `%n` for the page's title.
fn known(key: &str, lang: Lang) -> Option<&'static str> {
    let (english, french) = match key {
        "role" => (
            "What part does %n play in the story?",
            "Quel rôle joue %n dans l’histoire ?",
        ),
        "age" => ("How old is %n?", "Quel âge a %n ?"),
        "home" => ("Where does %n belong?", "D’où vient %n ?"),
        "groups" => (
            "Which families, factions or crews is %n part of?",
            "De quelles familles, factions ou bandes fait partie %n ?",
        ),
        "want" => ("What does %n want most?", "Que veut %n plus que tout ?"),
        "fear" => (
            "What does %n avoid at any cost?",
            "Que fuit %n à tout prix ?",
        ),
        "region" => (
            "In which region is %n?",
            "Dans quelle région se trouve %n ?",
        ),
        "people" => (
            "Who are the people who matter in %n?",
            "Qui sont les personnes qui comptent à %n ?",
        ),
        "category" => (
            "Which category does %n belong to?",
            "Dans quelle catégorie ranger %n ?",
        ),
        _ => return None,
    };
    Some(match lang {
        Lang::English => english,
        Lang::French => french,
    })
}

/// "What is Maren's eye colour?" or "Couleur des yeux de Maren ?" (no gender to guess).
fn fallback(label: &str, name: &str, lang: Lang) -> String {
    let label = label.trim();
    match lang {
        Lang::English => format!("What is {name}’s {}?", lower_first(label)),
        Lang::French if starts_with_vowel(name) => format!("{label} d’{name} ?"),
        Lang::French => format!("{label} de {name} ?"),
    }
}

/// Lowercases the first letter, unless the label starts with an acronym such as "DOB".
fn lower_first(label: &str) -> String {
    let mut chars = label.chars();
    match (chars.next(), chars.next()) {
        (Some(first), Some(second)) if second.is_uppercase() => {
            format!("{first}{second}{}", chars.as_str())
        },
        (Some(first), _) => first.to_lowercase().chain(label.chars().skip(1)).collect(),
        (None, _) => String::new(),
    }
}

/// Whether French elides "de" before `name` ("d’Iris").
fn starts_with_vowel(name: &str) -> bool {
    name.chars()
        .next()
        .is_some_and(|first| "aeiouyàâäéèêëîïôöùûüAEIOUYÀÂÉÈÊÎÔÙÛ".contains(first))
}

#[cfg(test)]
mod tests;
