//! The few git questions the fixture gate asks, about the repository at a given root.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// What to do when the history is missing.
const FETCH: &str = "the fixture gate needs the full git history: run `git fetch --unshallow` \
    (in GitHub Actions: `actions/checkout` with `fetch-depth: 0`)";

fn output(root: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .output()
        .map_err(|error| format!("cannot run git: {error}"))
}

/// Standard output of a git command that must succeed.
fn text(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = output(root, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!("`git {}` failed: {}", args.join(" "), out.status))
    }
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Fails unless `root` is the top of a git repository with a commit and its whole history.
pub(super) fn full_history(root: &Path) -> Result<(), String> {
    let top = output(root, &["rev-parse", "--show-toplevel"])?;
    let top = String::from_utf8_lossy(&top.stdout).trim().to_owned();
    let same = match (Path::new(&top).canonicalize(), root.canonicalize()) {
        (Ok(top), Ok(root)) => top == root,
        _ => false,
    };
    let head = output(root, &["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])?;
    if !same || !head.status.success() {
        return Err(format!("no git history here; {FETCH}"));
    }
    let grafts = text(root, &["rev-parse", "--git-path", "info/grafts"])?;
    if root.join(grafts.trim()).exists() {
        return Err("`.git/info/grafts` exists and would rewrite history: remove it".to_owned());
    }
    let shallow = text(root, &["rev-parse", "--is-shallow-repository"])?;
    if shallow.trim() != "false" {
        return Err(format!("this is a shallow clone; {FETCH}"));
    }
    Ok(())
}

/// A commit id and the ids of its parents.
pub(super) type Commit = (String, Vec<String>);

/// Every commit reachable from HEAD with its parents, parents first; nothing is simplified.
pub(super) fn commits(root: &Path) -> Result<Vec<Commit>, String> {
    let args = [
        "rev-list",
        "--full-history",
        "--topo-order",
        "--reverse",
        "--parents",
        "HEAD",
    ];
    let listed = lines(&text(root, &args)?);
    let mut found = Vec::new();
    for line in listed {
        let mut ids = line.split_whitespace().map(str::to_owned);
        if let Some(id) = ids.next() {
            found.push((id, ids.collect()));
        }
    }
    Ok(found)
}

/// What one commit changed under some paths: each path with its new object id, `None` when
/// it was deleted.
pub(super) type Changes = Vec<(String, Option<String>)>;

/// What every commit reachable from HEAD changed under `paths`, against its first parent (or
/// nothing, for a root commit), in one `git log`. A commit that is missing changed nothing.
pub(super) fn changes(root: &Path, paths: &[&str]) -> Result<BTreeMap<String, Changes>, String> {
    let mut args = vec![
        "log",
        "--raw",
        "-z",
        "--no-abbrev",
        "--no-renames",
        "--no-color",
        "--no-show-signature",
        "--root",
        "--full-history",
        "--diff-merges=first-parent",
        "--format=%x01%H",
        "HEAD",
        "--",
    ];
    args.extend(paths);
    let listed = text(root, &args)?;
    let mut found = BTreeMap::new();
    for chunk in listed.split('\x01').filter(|chunk| !chunk.is_empty()) {
        let mut fields = chunk.split('\0').map(str::trim);
        let id = fields.next().unwrap_or_default().to_owned();
        let mut changed = Vec::new();
        while let Some(info) = fields.next() {
            if info.is_empty() {
                continue;
            }
            let (Some(path), Some(blob)) = (fields.next(), info.split_whitespace().nth(3)) else {
                return Err(format!("unexpected `git log` output in commit {id}"));
            };
            let deleted = info.ends_with('D');
            changed.push((path.to_owned(), (!deleted).then(|| blob.to_owned())));
        }
        found.insert(id, changed);
    }
    Ok(found)
}

/// The bytes of the object `id`.
pub(super) fn blob(root: &Path, id: &str) -> Result<Vec<u8>, String> {
    let out = output(root, &["cat-file", "blob", id])?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(format!("cannot read object {id}"))
    }
}

/// The bytes of `path` in `commit`, or `None` when it has no such file.
pub(super) fn show(root: &Path, commit: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let object = format!("{commit}:{path}");
    let kind = output(root, &["cat-file", "-t", &object])?;
    if !kind.status.success() {
        return Ok(None);
    }
    let out = output(root, &["cat-file", "blob", &object])?;
    if out.status.success() {
        Ok(Some(out.stdout))
    } else {
        Err(format!("cannot read {path} in commit {commit}"))
    }
}

/// The object ids of the files under the folder `prefix` (ending in `/`) in `commit`.
pub(super) fn ids_at(
    root: &Path,
    commit: &str,
    prefix: &str,
) -> Result<BTreeMap<String, String>, String> {
    let listed = text(
        root,
        &["ls-tree", "-r", "-z", "--full-tree", commit, "--", prefix],
    )?;
    let mut found = BTreeMap::new();
    for record in listed.split('\0').filter(|record| !record.is_empty()) {
        let (info, path) = record
            .split_once('\t')
            .ok_or_else(|| format!("unexpected `git ls-tree` output in commit {commit}"))?;
        let id = info.split_whitespace().nth(2).unwrap_or_default();
        found.insert(path.to_owned(), id.to_owned());
    }
    Ok(found)
}

/// The object id git would give each file in `paths` (relative to `root`), byte for byte.
pub(super) fn ids_on_disk(root: &Path, paths: &[String]) -> Result<Vec<String>, String> {
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let fail = |error: std::io::Error| format!("cannot run git: {error}");
    let mut child = Command::new("git")
        .args(["hash-object", "--no-filters", "--stdin-paths"])
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(fail)?;
    let mut input = paths.join("\n");
    input.push('\n');
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input.as_bytes()).map_err(fail)?;
    }
    let out = child.wait_with_output().map_err(fail)?;
    if !out.status.success() {
        return Err(format!("`git hash-object` failed: {}", out.status));
    }
    Ok(lines(&String::from_utf8_lossy(&out.stdout)))
}

/// Files under `prefix` that git does not track, ignored ones included.
pub(super) fn untracked(root: &Path, prefix: &str) -> Result<Vec<String>, String> {
    Ok(lines(&text(root, &["ls-files", "--others", "--", prefix])?))
}

/// The files under the folder `prefix` on disk, relative to `root`.
pub(super) fn files_on_disk(root: &Path, prefix: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![prefix.trim_end_matches('/').to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&folder)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = format!("{folder}/{}", entry.file_name().to_string_lossy());
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found
}
