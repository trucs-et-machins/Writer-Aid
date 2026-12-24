//! Tests of `.github/scripts/self-build-needed.sh` in throwaway git repositories.

use std::path::{Path, PathBuf};
use std::process::Command;

use self::Change::{Add, Bump, Crlf, Move, Swap};
use crate::util;

const SCRIPT: &str = ".github/scripts/self-build-needed.sh";
const WORKFLOW: &str = ".github/workflows/self-build.yml";
pub(crate) const TOOLS: &str = "quality/tools.toml";
pub(crate) const CONTAINERFILE: &str = "packaging/appimage/Containerfile";
const BUILD_SH: &str = "packaging/appimage/build.sh";
const PACKAGE: &str = "editor/package.json";
const CONFIG: &str = "-c user.name=t -c user.email=t@example.invalid -c commit.gpgsign=false \
                      -c core.hooksPath=/dev/null -c core.excludesFile=/dev/null \
                      -c core.attributesFile=/dev/null";
const TRUNK: &str = "name = \"trunk\"\n";

/// A throwaway repository holding the project's script, filter, tools and recipe.
pub(crate) struct Repo(PathBuf);

impl Drop for Repo {
    fn drop(&mut self) {
        let _gone: std::io::Result<()> = std::fs::remove_dir_all(&self.0);
    }
}

fn command(program: &str, dir: &Path) -> Command {
    let mut command = Command::new(program);
    command.current_dir(dir).env("GIT_CONFIG_NOSYSTEM", "1");
    command.env("GIT_CONFIG_GLOBAL", "/dev/null");
    let inherited = "GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE GIT_CONFIG_PARAMETERS GIT_CONFIG_COUNT";
    for name in inherited.split(' ') {
        command.env_remove(name);
    }
    command
}

impl Repo {
    pub(crate) fn new(what: &str) -> Self {
        let name = format!("xtask-self-build-{}-{what}", std::process::id());
        let repo = Self(std::env::temp_dir().join(name));
        let _stale: std::io::Result<()> = std::fs::remove_dir_all(&repo.0);
        for rel in [SCRIPT, WORKFLOW, TOOLS, CONTAINERFILE] {
            let real = std::fs::read_to_string(util::root().join(rel)).unwrap();
            repo.put(rel, &real);
        }
        for rel in [BUILD_SH, "docs/a.md", PACKAGE] {
            repo.put(rel, "base\n");
        }
        repo.git(&["init", "-q"]);
        repo.commit();
        repo
    }

    fn git(&self, args: &[&str]) {
        let mut git = command("git", &self.0);
        git.args(CONFIG.split(' '));
        assert!(git.args(args).status().unwrap().success(), "git {args:?}");
    }

    pub(crate) fn commit(&self) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "c"]);
    }

    fn put(&self, rel: &str, text: &str) {
        let file = self.0.join(rel);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        util::write_atomic(&file, text.as_bytes()).unwrap();
    }

    fn read(&self, rel: &str) -> String {
        std::fs::read_to_string(self.0.join(rel)).unwrap_or_default()
    }

    pub(crate) fn edit(&self, rel: &str, from: &str, to: &str) {
        let text = self.read(rel);
        assert!(text.contains(from), "{rel} has no {from:?}");
        self.put(rel, &text.replacen(from, to, 1));
    }

    pub(crate) fn apply(&self, change: Change) {
        match change {
            Bump(tool) => {
                let name = format!("name = \"{tool}\"\nversion = \"");
                self.edit(TOOLS, &name, &format!("{name}9"));
            },
            Add(rel, line) => self.put(rel, &format!("{}{line}\n", self.read(rel))),
            Swap(from, to) => self.edit(TOOLS, from, to),
            Crlf => self.put(TOOLS, &self.read(TOOLS).replace('\n', "\r\n")),
            Move(from, to) => self.git(&["mv", from, to]),
        }
    }

    fn script(&self, args: &[&str]) -> Command {
        let mut bash = command("bash", &self.0);
        bash.arg(SCRIPT).args(args);
        bash
    }

    /// Commits `changes`, asks about that commit, then takes it back.
    pub(crate) fn verdict(&self, changes: &[Change]) -> String {
        for change in changes {
            self.apply(*change);
        }
        self.commit();
        let out = self.script(&["pull_request", "HEAD~1"]).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        self.git(&["reset", "-q", "--hard", "HEAD~1"]);
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }
}

/// One edit of a throwaway repository.
#[derive(Clone, Copy)]
pub(crate) enum Change {
    Bump(&'static str),
    Add(&'static str, &'static str),
    Swap(&'static str, &'static str),
    Crlf,
    Move(&'static str, &'static str),
}

type Case = (&'static str, &'static [Change]);

fn expect(repo: &Repo, verdict: &str, cases: &[Case]) {
    for (what, changes) in cases {
        assert_eq!(repo.verdict(changes), verdict, "{what}");
    }
}

#[test]
fn what_the_recipe_does_not_read_needs_no_build() {
    let cases: &[Case] = &[
        ("another tool's version", &[Bump("cargo-deny")]),
        ("only a comment", &[Add(TOOLS, "# note")]),
        (
            "a comment in another entry",
            &[Swap("\"cargo-deny\"\n", "\"cargo-deny\"\n# note\n")],
        ),
        (
            "an unfiltered odd name",
            &[Bump("cargo-vet"), Add("docs/café x.md", "x")],
        ),
    ];
    expect(&Repo::new("skip"), "false", cases);
}

#[test]
fn any_other_change_of_the_tools_builds() {
    let cases: &[Case] = &[
        ("tauri-cli", &[Bump("tauri-cli")]),
        ("trunk", &[Bump("trunk")]),
        ("wasm-bindgen-cli", &[Bump("wasm-bindgen-cli")]),
        ("cargo-auditable", &[Bump("cargo-auditable")]),
        ("check line", &[Swap("\"deny\"", "\"denx\"")]),
        ("renamed", &[Swap("\"cargo-fuzz\"", "\"cargo-fuzzz\"")]),
        (
            "moved",
            &[
                Swap("\"cargo-deny\"", "\"cargo-tmp\""),
                Swap("\"cargo-vet\"", "\"cargo-deny\""),
                Swap("\"cargo-tmp\"", "\"cargo-vet\""),
            ],
        ),
        (
            "added",
            &[Add(TOOLS, "[[tool]]\nname = \"new\"\nversion = \"1\"")],
        ),
        ("removed", &[Swap("name = \"cargo-cyclonedx\"\n", "")]),
        ("another key", &[Add(TOOLS, "extra = 1")]),
        ("unparsable", &[Add(TOOLS, "name = [")]),
        (
            "comment after trunk's name",
            &[Swap(TRUNK, "name = \"trunk\"\n# note\n")],
        ),
        (
            "version before name",
            &[
                Swap(TRUNK, ""),
                Swap("check = [\"trunk\"", "name = \"trunk\"\ncheck = [\"trunk\""),
            ],
        ),
        ("CRLF", &[Crlf]),
    ];
    expect(&Repo::new("tools"), "true", cases);
}

#[test]
fn any_filtered_file_builds() {
    let cases: &[Case] = &[
        ("Containerfile", &[Add(CONTAINERFILE, "# x")]),
        ("build.sh", &[Add(BUILD_SH, "x")]),
        ("the workflow", &[Add(WORKFLOW, "# x")]),
        ("editor/package.json", &[Add(PACKAGE, "x")]),
        (
            "an accented name",
            &[Add("packaging/appimage/café.md", "x")],
        ),
        (
            "quotes and a space",
            &[Add("packaging/appimage/a \"b\".md", "x")],
        ),
        ("a rename out", &[Move(BUILD_SH, "docs/build.sh")]),
    ];
    let repo = Repo::new("files");
    for (what, changes) in cases {
        let with_bump = [&[Bump("cargo-deny")], *changes].concat();
        assert_eq!(
            repo.verdict(&with_bump),
            "true",
            "{what} and a tool version"
        );
    }
    expect(&repo, "true", cases);
    expect(&repo, "true", &[("only a doc", &[Add("docs/a.md", "x")])]);
}

#[test]
fn doubt_builds_and_a_failure_is_not_a_skip() {
    let repo = Repo::new("doubt");
    repo.apply(Bump("cargo-deny"));
    repo.commit();
    let missing = "1".repeat(40);
    for args in [
        ["pull_request", missing.as_str()],
        ["pull_request", ""],
        ["schedule", "HEAD~1"],
        ["workflow_dispatch", "HEAD~1"],
    ] {
        let out = repo.script(&args).output().unwrap();
        assert_eq!(out.stdout, b"true\n", "{args:?}");
    }
    let mut broken = repo.script(&["pull_request", "HEAD~1"]);
    broken.env("TMPDIR", repo.0.join("nowhere"));
    let out = broken.output().unwrap();
    assert!(!out.status.success() && out.stdout.is_empty(), "{out:?}");
    let entry = "- packaging/appimage/**";
    repo.edit(WORKFLOW, entry, &format!("{entry}  # note"));
    repo.commit();
    let again = repo.verdict(&[Bump("cargo-vet")]);
    assert_eq!(again, "true", "a filter entry with a trailing comment");
    repo.apply(Add(TOOLS, "name = ["));
    repo.apply(Swap(TRUNK, "name = [\n"));
    repo.commit();
    let fixed = repo.verdict(&[Add(TOOLS, "# x")]);
    assert_eq!(fixed, "true", "a base the recipe cannot read");
}
