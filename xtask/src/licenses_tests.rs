//! Tests for the pure part of `cargo xtask licenses`.

use crate::licenses_borrowed::LISTED;
use crate::licenses_text::{
    APACHE_2, Component, Group, IJG_SENTENCE, fallback, group, render, tidy,
};

/// Collapses all whitespace: texts that differ only in spacing share one copy in the file.
fn flat(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The notices of the listed crates shipped with the given `name version` labels.
fn borrowed_notices(shipped: &[&str]) -> Vec<Component> {
    let labels: Vec<String> = shipped.iter().map(|label| (*label).to_owned()).collect();
    crate::licenses_borrowed::components(&labels).unwrap()
}

fn component(label: &str, texts: &[&str]) -> Component {
    Component {
        label: label.to_owned(),
        texts: texts.iter().map(|&text| text.to_owned()).collect(),
    }
}

#[test]
fn identical_texts_are_kept_once() {
    let groups = group(&[
        component("b 2.0", &["MIT text\r\n"]),
        component("a 1.0", &["MIT text", "Apache text"]),
        component("c 0.1", &["  MIT   text  "]),
    ]);
    assert_eq!(
        groups,
        [
            Group {
                used_by: vec!["a 1.0".to_owned()],
                text: "Apache text".to_owned(),
            },
            Group {
                used_by: vec!["a 1.0".to_owned(), "b 2.0".to_owned(), "c 0.1".to_owned()],
                text: "MIT text".to_owned(),
            },
        ],
        "spacing is ignored; the first component's copy is shown; sorted"
    );
}

#[test]
fn the_order_of_components_does_not_matter() {
    let one = [component("x 1", &["T"]), component("y 1", &["U"])];
    let two = [component("y 1", &["U"]), component("x 1", &["T"])];
    assert_eq!(
        render(2, &[], &group(&one)),
        render(2, &[], &group(&two)),
        "stable"
    );
}

#[test]
fn a_choice_takes_the_preferred_license() {
    let texts = fallback("Zlib OR Apache-2.0 OR MIT", "Ann <ann@example.org>").unwrap();
    assert_eq!(texts.len(), 1, "one license of the choice");
    assert!(
        texts[0].starts_with("Copyright (c) Ann <ann@example.org>\n"),
        "MIT, filled in"
    );
    assert_eq!(
        fallback("Apache-2.0/MIT", "x").unwrap().len(),
        1,
        "old slash form"
    );
    let boost = fallback("BSL-1.0", "x").unwrap();
    assert!(boost[0].starts_with("Boost Software License"), "Boost");
    assert_eq!(fallback("Apache-2.0", "x").unwrap()[0], APACHE_2, "Apache");
}

#[test]
fn every_license_of_a_conjunction_is_included() {
    let texts = fallback("(MIT OR Apache-2.0) AND BSD-3-Clause", "x").unwrap();
    assert_eq!(texts.len(), 3, "all named licenses, to be safe");
    let mpl = fallback("MPL-2.0", "x").unwrap();
    assert!(
        mpl[0].contains("https://mozilla.org/MPL/2.0/"),
        "MPL notice"
    );
    assert!(
        fallback("Apache-2.0 WITH LLVM-exception", "x").is_ok(),
        "exception skipped"
    );
}

#[test]
fn an_unknown_license_fails() {
    assert!(fallback("GPL-3.0-only", "x").is_err(), "no text to show");
    assert!(fallback("", "x").is_err(), "no license at all");
}

#[test]
fn the_file_lists_sources_and_texts() {
    let groups = group(&[component("a 1", &["T"])]);
    let out = render(
        1,
        &["a 1: https://crates.io/crates/a/1".to_owned()],
        &groups,
    );
    assert!(out.contains("1 open-source components"), "{out}");
    assert!(
        out.contains("  a 1: https://crates.io/crates/a/1\n"),
        "{out}"
    );
    assert!(out.contains("Used by: a 1\n"), "{out}");
    assert_eq!(tidy("\n\nx  \r\ny\n\n"), "x\ny", "tidy");
}

#[test]
fn the_file_names_the_independent_jpeg_group_and_every_notice() {
    let mut components = crate::licenses_installer::components();
    let borrowed = crate::licenses_borrowed::components(&["png 0.18.1".to_owned()]);
    components.extend(borrowed.unwrap());
    let out = render(components.len(), &[], &group(&components));
    assert!(out.contains(IJG_SENTENCE), "intro sentence");
    for needle in [
        "Sean Barrett",
        "Tatu Saloranta",
        "Microsoft Corporation",
        "Common Public License",
        "Apache License",
    ] {
        assert!(out.contains(needle), "{needle}");
    }
    assert!(!out.contains("/home/"), "no local path");
}

#[test]
fn every_listed_and_installer_text_appears_whole() {
    let shipped: Vec<String> = LISTED
        .iter()
        .map(|entry| format!("{} {}", entry.name, entry.version))
        .collect();
    let mut components = crate::licenses_borrowed::components(&shipped).unwrap();
    components.extend(crate::licenses_installer::components());
    let out = flat(&render(components.len(), &[], &group(&components)));
    for entry in LISTED {
        for text in entry.texts {
            assert!(
                out.contains(&flat(text)),
                "{} {}",
                entry.name,
                entry.version
            );
        }
    }
    for part in crate::licenses_installer::components() {
        for text in &part.texts {
            assert!(out.contains(&flat(text)), "{}", part.label);
        }
    }
}

#[test]
fn shipped_image_webp_and_jpeg_decoder_bring_their_notices() {
    let found = borrowed_notices(&["image-webp 0.2.5", "jpeg-decoder 0.3.2"]);
    let labels: Vec<&str> = found.iter().map(|c| c.label.as_str()).collect();
    assert!(
        labels
            .iter()
            .any(|l| l.starts_with("image-webp 0.2.5 (borrowed code")),
        "{labels:?}"
    );
    assert!(
        labels
            .iter()
            .any(|l| l.starts_with("jpeg-decoder 0.3.2 (borrowed code")),
        "{labels:?}"
    );
    let out = flat(&render(found.len(), &[], &group(&found)));
    for entry in LISTED
        .iter()
        .filter(|e| e.name == "image-webp" || e.name == "jpeg-decoder")
    {
        for text in entry.texts {
            assert!(out.contains(&flat(text)), "{}", entry.name);
        }
    }
}

#[test]
fn the_about_page_carries_the_same_sentence() {
    let about = include_str!("../../crates/ui/src/screens/settings/about.rs");
    assert!(about.contains(IJG_SENTENCE), "About page sentence");
}

#[test]
fn the_rust_standard_library_comes_from_the_toolchain() {
    let found = crate::licenses_rust::components().unwrap();
    assert!(
        found[0].label.starts_with("Rust standard library "),
        "{}",
        found[0].label
    );
    assert!(found.len() > 10, "vendored packages");
    let project = &found[0].texts[0];
    assert!(project.contains("The Rust Project Developers (see https://thanks.rust-lang.org)"));
    assert!(!project.contains("<year>"), "year placeholder replaced");
    assert!(
        found
            .iter()
            .skip(1)
            .all(|c| c.label.ends_with("(in the Rust standard library)")),
        "vendored labels"
    );
}
