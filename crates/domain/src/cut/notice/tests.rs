use proptest::prelude::*;

use super::passages_gone;
use crate::words::count_words;

/// `n` made-up words, the same for the same `seed`, starting with "The".
fn passage(seed: u32, n: u32) -> String {
    let word = |i: u32| {
        let mut x = seed
            .wrapping_mul(7919)
            .wrapping_add(i.wrapping_mul(104_729));
        let mut word = String::new();
        for _ in 0..5 {
            x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345) % 2_147_483_648;
            word.extend(char::from_u32(u32::from(b'a') + (x >> 8) % 26));
        }
        word
    };
    let rest: Vec<String> = (1..n).map(word).collect();
    format!("The {}.", rest.join(" "))
}

fn page(parts: &[&str]) -> String {
    parts.join("\n\n")
}

fn cuts(base: &str, after: &str) -> Vec<String> {
    let gone = passages_gone(base, after);
    let text = |range: core::ops::Range<usize>| base.get(range).unwrap().to_owned();
    gone.passages.into_iter().map(text).collect()
}

fn four() -> [String; 4] {
    [
        passage(1, 70),
        passage(2, 60),
        passage(3, 80),
        passage(4, 90),
    ]
}

#[test]
fn a_deleted_paragraph_is_kept_word_for_word() {
    let [a, b, c, d] = four();
    let base = page(&[&a, &b, &c, &d]);
    assert_eq!(cuts(&base, &page(&[&a, &c, &d])), [b.as_str()], "inside");
    assert_eq!(cuts(&base, &page(&[&b, &c, &d])), [a], "the first");
    assert_eq!(
        cuts(&base, &page(&[&passage(1, 70), &b, &c])),
        [d],
        "the last"
    );
    assert!(passages_gone(&base, "").only_removed, "everything");
}

#[test]
fn a_deleted_sentence_starts_where_the_sentence_did() {
    let [a, b, c, _] = four();
    let base = format!("{a} {b} {c}");
    assert_eq!(cuts(&base, &format!("{a} {c}")), [b]);
}

#[test]
fn two_paragraphs_keep_their_last_full_stop() {
    let [a, b, c, _] = four();
    let base = page(&[&a, "So.", &b, &c]);
    assert_eq!(cuts(&base, &page(&[&a, &c])), [page(&["So.", &b])]);
    assert_eq!(cuts(&page(&[&a, "So.", &b]), &a), [page(&["So.", &b])]);
}

#[test]
fn more_than_forty_words_count() {
    let [a, _, c, _] = four();
    for (words, kept) in [(40, 0), (41, 1)] {
        let short = passage(9, words);
        assert_eq!(count_words(&short), words, "the test's own passage");
        let base = page(&[&a, &short, &c]);
        assert_eq!(cuts(&base, &page(&[&a, &c])).len(), kept, "{words}");
    }
}

#[test]
fn typing_elsewhere_in_the_same_save_hides_nothing() {
    let [a, b, c, d] = four();
    let base = page(&[&a, &b, &c, &d]);
    let after = page(&[&a, &c, &d, "And so it ended."]);
    assert_eq!(cuts(&base, &after), [b.as_str()], "typed at the end");
    assert_eq!(cuts(&base, &page(&[&a, &c])), [b, d], "two at once");
}

#[test]
fn moved_reflowed_and_lightly_revised_text_is_no_cut() {
    let [a, b, c, d] = four();
    let base = page(&[&a, &b, &c, &d]);
    assert!(cuts(&base, &page(&[&a, &c, &d, &b])).is_empty(), "moved");
    assert!(
        cuts(&base, &base.replace("\n\n", " ")).is_empty(),
        "reflowed"
    );
    let mut words: Vec<&str> = b.split(' ').collect();
    for at in [10, 30, 50] {
        words[at] = "changed";
    }
    let revised = page(&[&a, &words.join(" "), &c, &d]);
    assert!(cuts(&base, &revised).is_empty(), "revised");
}

#[test]
fn a_paste_over_a_passage_keeps_the_old_one() {
    let [a, b, c, _] = four();
    let base = page(&[&a, &b, &c]);
    assert_eq!(cuts(&base, &page(&[&a, &passage(8, 50), &c])), [b]);
}

#[test]
fn find_and_replace_is_no_cut() {
    let base = page(&[&passage(1, 200)]);
    for step in [8, 20] {
        let words = base.split(' ').enumerate();
        let after: Vec<&str> = words
            .map(|(i, word)| if i % step == 0 { "Mara" } else { word })
            .collect();
        assert!(cuts(&base, &after.join(" ")).is_empty(), "every {step}th");
    }
}

#[test]
fn a_repeated_phrase_does_not_split_a_passage() {
    let [a, b, c, _] = four();
    let refrain = "for the first time in years";
    let long = format!("{b} And {refrain} she slept. {}", passage(7, 30));
    let base = page(&[&a, &long, &c, refrain]);
    let rest = page(&[&a, &c, refrain]);
    assert_eq!(cuts(&base, &rest), [long.as_str()], "only cut");
    assert_eq!(cuts(&base, &format!("{rest} More.")), [long], "and typed");
}

/// `text` with one word in `step` changed.
fn revised(text: &str, step: usize) -> String {
    let words = text.split(' ').enumerate();
    let new: Vec<&str> = words
        .map(|(i, word)| {
            if i % step == step / 2 {
                "changed"
            } else {
                word
            }
        })
        .collect();
    new.join(" ")
}

#[test]
fn comments_count_and_never_hide_the_prose_after_them() {
    let [a, b, c, _] = four();
    let base = format!("{a} %%ask Mara about it%% {b} %%check%% {c}");
    let found = cuts(&base, &format!("{a} %%ask%% {c}"));
    assert_eq!(found.len(), 1);
    assert!(found[0].contains(&b), "{found:?}");
}

#[test]
fn accents_and_curly_quotes_are_never_split() {
    let [a, _, c, _] = four();
    let long = "« Été », dit-elle, l’œil posé là, l’Île. ".repeat(12);
    let base = format!("{a}\n\né{long}\n\nè{c}");
    let after = format!("{a}\n\nè{c}");
    assert_eq!(cuts(&base, &after), [format!("é{}", long.trim_end())]);
}

proptest! {
    #[test]
    fn any_two_texts_are_compared_without_a_crash(
        base in "[ab é’\n]{0,300}", after in "[ab é’\n]{0,300}",
    ) {
        for range in passages_gone(&base, &after).passages {
            prop_assert!(base.get(range).is_some());
        }
    }

    #[test]
    fn a_passage_taken_out_whole_is_found_whole(
        words in 41_u32..200, seed in 10_u32..1000, typed in any::<bool>(),
    ) {
        let [a, b, c, _] = four();
        let long = passage(seed, words);
        let base = page(&[&a, &long, &b, &c]);
        let end = if typed { "Typed." } else { "" };
        let after = format!("{}{end}", page(&[&a, &b, &c]));
        prop_assert_eq!(cuts(&base, &after), vec![long]);
    }

    #[test]
    fn a_passage_taken_out_beside_revised_text_is_found(
        words in 41_u32..200, seed in 10_u32..1000, step in 6_usize..30, before in any::<bool>(),
    ) {
        let long = passage(seed, words);
        let rest = passage(3, 300);
        let (base, after) = if before {
            (page(&[&rest, &long, &passage(1, 70)]), page(&[&revised(&rest, step), &passage(1, 70)]))
        } else {
            (page(&[&passage(1, 70), &long, &rest]), page(&[&passage(1, 70), &revised(&rest, step)]))
        };
        let found = cuts(&base, &after);
        prop_assert!(found.iter().any(|cut| cut.contains(&long)), "{:?}", found);
    }
}
