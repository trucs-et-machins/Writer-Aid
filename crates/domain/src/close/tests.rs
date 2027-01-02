use super::{Close, close, is_slip};

#[test]
fn close_names_by_kind() {
    for (a, b, how) in [
        ("Eloise", "Éloïse", Some(Close::Same)),
        ("Mckay", "McKay", Some(Close::Same)),
        ("Thessalie", "Thessaly", Some(Close::Sound)),
        ("Philippe", "Filipe", Some(Close::Sound)),
        ("Thsesaly", "Thessaly", Some(Close::Sound)),
        ("Marin", "Maren", Some(Close::Letter)),
        ("Anna", "Hanna", Some(Close::Letter)),
        ("Iris", "Iris", None),
        ("Corvin", "Maren", None),
        ("", "Iris", None),
    ] {
        assert_eq!(close(a, b), how, "{a} {b}");
        assert_eq!(close(b, a), how, "{b} {a}");
    }
}

#[test]
fn people_told_apart_are_not_slips() {
    for (word, name) in [
        ("Marin", "Maren"),
        ("Jeanne", "Jean"),
        ("Louise", "Louis"),
        ("Danielle", "Daniel"),
        ("Martine", "Martin"),
        ("Helena", "Elena"),
        ("Thessa", "Thessaly"),
        ("Maria", "Marie"),
        ("Vantongerens", "Vantongeren"),
        ("Catherine", "Katherine"),
        ("Alexandra", "Alexandre"),
    ] {
        assert_eq!(is_slip(word, name), None, "{word} {name}");
    }
}

#[test]
fn slips_of_long_names_are_kept() {
    for (word, name) in [
        ("Gullmare", "Gullmere"),
        ("Gullmer", "Gullmere"),
        ("Vantongren", "Vantongeren"),
        ("Crumblefort", "Crumbleford"),
        ("Corvinn", "Corvin"),
        ("Jean Marc", "Jean-Marc"),
    ] {
        assert!(is_slip(word, name).is_some(), "{word} {name}");
    }
}
