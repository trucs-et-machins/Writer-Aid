use super::{Slip, find_slips};
use crate::close::Close;

fn slips(text: &str, names: &[&str]) -> Vec<(String, String, Close)> {
    let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
    find_slips(&[text], &names, &[])
        .into_iter()
        .map(
            |Slip {
                 word, right, close, ..
             }| (word, right, close),
        )
        .collect()
}

fn words(text: &str, names: &[&str]) -> Vec<String> {
    slips(text, names)
        .into_iter()
        .map(|(word, ..)| word)
        .collect()
}

#[test]
fn a_name_that_sounds_alike_is_found_in_both_languages() {
    let text = "Then Thessalie spoke of d’Éloise. We met Eloise’s aunt.";
    let found = slips(text, &["Thessaly Brandt", "Éloïse"]);
    let expected = [
        ("Thessalie", "Thessaly", Close::Sound),
        ("Éloise", "Éloïse", Close::Same),
        ("Eloise", "Éloïse", Close::Same),
    ];
    assert_eq!(
        found,
        expected.map(|(a, b, c)| (a.to_owned(), b.to_owned(), c)),
        "three slips"
    );
}

#[test]
fn a_lost_hyphen_or_apostrophe_is_found() {
    assert_eq!(
        words("We saw Port Ervel and ONeill.", &["Port-Ervel", "O’Neill"]),
        ["Port Ervel", "ONeill"],
        "joined"
    );
}

#[test]
fn one_letter_apart_has_to_be_rare_and_alone() {
    let often = "He saw Gullmere. ".repeat(4);
    let names = ["Gullmere"];
    assert_eq!(
        words(&format!("{often}He left Gullmare."), &names),
        ["Gullmare"],
        "once against four"
    );
    assert!(
        words("He saw Gullmere. He left Gullmare.", &names).is_empty(),
        "as usual as the name"
    );
    assert!(
        words(&format!("{often}Not Gullmere but Gullmare."), &names).is_empty(),
        "both in a sentence"
    );
    assert!(
        words(&format!("{often}He met Odo Gullmare."), &names).is_empty(),
        "another first name"
    );
}

#[test]
fn a_family_name_is_known_by_its_first_name() {
    assert_eq!(
        words("She met Ambrose Tul there.", &["Ambrose Tull"]),
        ["Tul"],
        "after Ambrose"
    );
    assert!(
        words("She met Louise Tull there.", &["Louis Tull"]).is_empty(),
        "a sister"
    );
}

#[test]
fn other_people_plurals_and_common_words_are_left_alone() {
    let usual = "We saw Maren, Vantongeren and Saltglass. ".repeat(9);
    let names = ["Maren", "Vantongeren", "Saltglass", "Thessaly Brandt"];
    for text in [
        "Marin left.",
        "The Vantongerens left.",
        "Thessalie Vale left.",
        "Saltgrass grows. The saltgrass grew.",
    ] {
        assert!(
            words(&format!("{usual}{text}"), &names).is_empty(),
            "{text}"
        );
    }
}
