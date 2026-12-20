use wa_api::LensLanguage;

use super::{Lang, guess, language, prompt};

#[test]
fn built_in_fields_have_their_own_questions() {
    assert_eq!(
        prompt("age", "Age", "Maren", Lang::English),
        "How old is Maren?"
    );
    assert_eq!(
        prompt("age", "Âge", "Maren", Lang::French),
        "Quel âge a Maren ?"
    );
    assert_eq!(
        prompt("want", "Want", "Iris", Lang::English),
        "What does Iris want most?"
    );
    assert_eq!(
        prompt("region", "Region", "The Archive", Lang::French),
        "Dans quelle région se trouve The Archive ?"
    );
}

#[test]
fn a_renamed_built_in_field_keeps_its_question() {
    assert_eq!(
        prompt("age", "Years", "Maren", Lang::English),
        "How old is Maren?"
    );
}

#[test]
fn custom_fields_fall_back_to_their_label() {
    assert_eq!(
        prompt("eyes", "Eye colour", "Maren", Lang::English),
        "What is Maren’s eye colour?"
    );
    assert_eq!(
        prompt("eyes", "Couleur des yeux", "Maren", Lang::French),
        "Couleur des yeux de Maren ?"
    );
    assert_eq!(
        prompt("eyes", "Couleur des yeux", "Iris", Lang::French),
        "Couleur des yeux d’Iris ?",
        "elision"
    );
    assert_eq!(
        prompt("dob", "DOB", "Iris", Lang::English),
        "What is Iris’s DOB?",
        "acronyms keep their case"
    );
}

#[test]
fn the_lens_setting_picks_the_language() {
    let french = "Elle est dans la bibliothèque avec les archives et le gardien.";
    assert_eq!(language(LensLanguage::English, french), Lang::English);
    assert_eq!(language(LensLanguage::French, "The keeper"), Lang::French);
    assert_eq!(language(LensLanguage::Auto, french), Lang::French);
}

#[test]
fn the_guess_reads_common_words_and_ties_are_english() {
    assert_eq!(guess("She kept the keys of the stacks."), Lang::English);
    assert_eq!(guess("Il garde les clés de la réserve."), Lang::French);
    assert_eq!(guess(""), Lang::English, "nothing to read");
    assert_eq!(guess("Maren Oyelaran"), Lang::English, "names only");
}
