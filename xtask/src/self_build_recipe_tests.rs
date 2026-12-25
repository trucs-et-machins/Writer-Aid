//! Tests of the tool list `.github/scripts/self-build-needed.sh` reads from the Containerfile.

use crate::self_build_tests::Change::{Add, Bump, Move};
use crate::self_build_tests::{CONTAINERFILE, Repo};

const LIST: &str = "for tool in tauri-cli trunk wasm-bindgen-cli cargo-auditable; do";

#[test]
fn a_fifth_tool_of_the_recipe_counts() {
    let repo = Repo::new("fifth");
    repo.edit(
        CONTAINERFILE,
        "cargo-auditable; do",
        "cargo-auditable cargo-shear; do",
    );
    repo.commit();
    assert_eq!(
        repo.verdict(&[Bump("cargo-shear")]),
        "true",
        "the fifth tool alone"
    );
    assert_eq!(
        repo.verdict(&[Bump("cargo-deny")]),
        "false",
        "another tool alone"
    );
}

#[test]
fn two_loop_heads_on_one_line_build() {
    let repo = Repo::new("one-line");
    let two = "for tool in tauri-cli trunk; do :; done && for tool in wasm-bindgen-cli cargo-auditable; do";
    repo.edit(CONTAINERFILE, LIST, two);
    repo.commit();
    assert_eq!(
        repo.verdict(&[Bump("cargo-auditable")]),
        "true",
        "two loops on one line"
    );
}

#[test]
fn two_loop_heads_on_two_lines_build() {
    let repo = Repo::new("two-lines");
    repo.apply(Add(CONTAINERFILE, "for tool in trunk; do :; done"));
    repo.commit();
    assert_eq!(
        repo.verdict(&[Bump("cargo-deny")]),
        "true",
        "two loops on two lines"
    );
}

#[test]
fn a_comment_and_a_renamed_loop_build() {
    let repo = Repo::new("comment");
    let text = "# for tool in trunk; do\n  && for t in tauri-cli trunk wasm-bindgen-cli cargo-auditable; do";
    repo.edit(CONTAINERFILE, LIST, text);
    repo.commit();
    assert_eq!(
        repo.verdict(&[Bump("cargo-auditable")]),
        "true",
        "a comment and a loop"
    );
}

#[test]
fn an_empty_tool_list_builds() {
    let repo = Repo::new("empty");
    repo.edit(CONTAINERFILE, LIST, "for tool in ; do");
    repo.commit();
    assert_eq!(repo.verdict(&[Bump("cargo-deny")]), "true", "an empty list");
}

#[test]
fn a_base_without_a_containerfile_builds() {
    let repo = Repo::new("gone");
    repo.apply(Move(CONTAINERFILE, "docs/Containerfile"));
    repo.commit();
    assert_eq!(
        repo.verdict(&[Bump("cargo-deny")]),
        "true",
        "no Containerfile"
    );
}
