//! The bound on the work: long scenes at their worst. Loose limits, so debug builds pass;
//! for real numbers run with `--release -- speed --nocapture`.

use std::time::Instant;

use super::plain;

/// `count` words drawn from `kinds` different ones, a paragraph every `every` words.
fn prose(count: usize, kinds: usize, every: usize, seed: usize) -> String {
    let mut state = seed;
    let mut out = String::new();
    for at in 1..=count {
        state = (state * 1_103_515_245 + 12_345) % 2_147_483_648;
        out.push('w');
        out.push_str(&((state >> 8) % kinds).to_string());
        out.push_str(if at % every == 0 { ".\n\n" } else { " " });
    }
    out
}

#[test]
fn a_long_scene_is_compared_in_time_whatever_changed() {
    let light = |text: &str| text.replace("w7 ", "w8 new ");
    let scene = prose(20_000, 400, 60, 1);
    let cases = [
        ("rewritten", scene.clone(), prose(20_000, 400, 60, 2)),
        (
            "rewritten, few words",
            prose(20_000, 40, 60, 1),
            prose(20_000, 40, 60, 2),
        ),
        (
            "one paragraph",
            prose(20_000, 400, 99_999, 1),
            prose(20_000, 400, 99_999, 2),
        ),
        (
            "one word a line",
            prose(20_000, 3_000, 1, 1),
            prose(20_000, 3_000, 1, 2),
        ),
        (
            "short lines",
            prose(20_000, 60, 5, 1),
            prose(20_000, 60, 5, 2),
        ),
        ("light edit", scene.clone(), light(&scene)),
        ("the same", scene.clone(), scene),
    ];
    for (name, old, new) in cases {
        let start = Instant::now();
        let found = plain(&old, &new);
        let spent = start.elapsed();
        println!("{name}: {spent:?}, {} passages", found.passages.len());
        assert!(spent.as_secs() < 20, "{name}: {spent:?}");
    }
}

#[test]
fn odd_texts_do_not_take_longer_and_longer() {
    let cases = [
        ("dots", ".".repeat(100_000)),
        ("tags", "<big>a ".repeat(5_000)),
        ("links", "[[Iris]] and ".repeat(20_000)),
        ("comments", "%%a%% b\n".repeat(20_000)),
        ("emphasis", "*a **b ".repeat(5_000)),
    ];
    for (name, text) in cases {
        let start = Instant::now();
        let _found = plain(&text, &format!("{text} end"));
        let spent = start.elapsed();
        println!("{name}: {spent:?}");
        assert!(spent.as_secs() < 20, "{name}: {spent:?}");
    }
}
