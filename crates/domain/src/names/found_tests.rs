//! Which names a manuscript offers, and where it says they are.

use super::{Harvested, harvest_names};

fn harvest(bodies: &[&str]) -> Vec<Harvested> {
    harvest_names(bodies, &[], 1)
}

#[test]
fn a_sentence_offers_its_names_whole_and_nothing_else() {
    let table: [(&str, &[&str]); 25] = [
        ("She met Odalys Pell there.", &["Odalys Pell"]),
        ("Morning came.", &[]),
        ("“Morning,” she said.", &[]),
        ("It was late. Morning came.", &[]),
        ("It was late, Morning.", &["Morning"]),
        ("They took Iris’s cup and Bram's.", &["Bram", "Iris"]),
        ("She met O’Neill at the quay.", &["O’Neill"]),
        ("We asked Sinead O'Connor's son.", &["Sinead O'Connor"]),
        ("Il voit D’Artagnan.", &["Artagnan"]),
        ("They say Iris’ll come.", &["Iris"]),
        ("It read IRIS’S CUP.", &[]),
        ("Il va à l’Archive.", &["Archive"]),
        ("Il lit L’Archive.", &["Archive"]),
        ("L’Archive brûle.", &[]),
        ("l’Archive brûle.", &["Archive"]),
        ("We saw Jean-Pierre and Émile.", &["Jean-Pierre", "Émile"]),
        ("We took Plan B.", &["Plan B"]),
        ("We saw NATO, TK and the UN.", &[]),
        (
            "We saw Anna Maria Della Rosa here.",
            &["Anna Maria Della Rosa"],
        ),
        ("We saw Anna Maria Della Rosa Bianchi here.", &[]),
        ("We saw Anna, Maria.", &["Anna", "Maria"]),
        ("[[the Wick]] ran to Bram.", &["Bram"]),
        ("See [[the Wick]].\nThen [[the Odalys]] ran.", &[]),
        ("Rain.\n[[the Wick]] ran.\nHe saw [[the Odalys]].", &[]),
        ("# He met Wick", &[]),
    ];
    for (sentence, offered) in table {
        let mut names: Vec<String> = harvest(&[sentence]).into_iter().map(|n| n.name).collect();
        names.sort();
        assert_eq!(names, offered, "{sentence}");
    }
}

#[test]
fn an_example_points_at_the_name_on_any_line() {
    let bodies = [
        "Une clé.\n\n  Là, É vit Odalys Pell.\nThen she saw Wick’s cup.",
        "# To Wick\r\nHe went à l’Archive.\nHe met Wick",
    ];
    let found = harvest(&bodies);
    for name in ["Odalys Pell", "Wick", "Archive"] {
        assert!(found.iter().any(|n| n.name == name), "{name} is offered");
    }
    for name in &found {
        for at in &name.examples {
            let there = bodies[at.body].get(at.start..at.end);
            assert_eq!(there, Some(name.name.as_str()), "text {}", at.body);
        }
    }
}

#[test]
fn a_name_shows_its_first_place_in_the_first_two_texts() {
    let found = harvest(&["He met Wick and Wick.", "None.", "No Wick.", "To Wick."]);
    let wick = found.iter().find(|name| name.name == "Wick").unwrap();
    assert_eq!((wick.count, wick.bodies), (4, 3), "all are counted");
    let places: Vec<(usize, usize)> = wick.examples.iter().map(|e| (e.body, e.start)).collect();
    assert_eq!(places, [(0, 7), (2, 3)], "two are shown");
}
