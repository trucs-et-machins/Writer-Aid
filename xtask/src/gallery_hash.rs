//! Content hashes of a screen's sources, from git's object hash. The same bytes always give the
//! same value, whatever their modification dates say.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::Stdio;

use crate::failure::Failure;
use crate::gallery::GATE;
use crate::util::{capture, cmd, root};

/// The files under `sources` (files or folders, from the root) that git tracks or would add,
/// sorted and without duplicates.
pub(crate) fn source_files(sources: &[String]) -> Result<Vec<String>, Failure> {
    if sources.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec!["ls-files", "-z", "-co", "--exclude-standard", "--"];
    args.extend(sources.iter().map(String::as_str));
    let text = capture(GATE, &mut cmd("git", &args))?;
    let mut files: Vec<String> = text
        .split('\0')
        .filter(|rel| !rel.is_empty())
        .map(str::to_owned)
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// The content hash of a screen's sources, from the root.
pub(crate) fn source_hash(sources: &[String]) -> Result<String, Failure> {
    hash_files(&root(), &source_files(sources)?)
}

/// Hash of the content of `files` under `base`: their sorted relative paths with the object hash
/// of each file's bytes. A file that is gone counts as `deleted`.
pub(crate) fn hash_files(base: &Path, files: &[String]) -> Result<String, Failure> {
    let mut sorted = files.to_vec();
    sorted.sort();
    sorted.dedup();
    let present: Vec<&str> = sorted
        .iter()
        .map(String::as_str)
        .filter(|rel| base.join(rel).is_file())
        .collect();
    let objects = object_hashes(base, &present)?;
    let lines: Vec<String> = sorted
        .iter()
        .map(|rel| {
            let object = objects.get(rel).map_or("deleted", String::as_str);
            format!("{rel}\t{object}\n")
        })
        .collect();
    hash_text(&lines.concat())
}

/// The object hash of each of `files` (relative to `base`), by path.
fn object_hashes(base: &Path, files: &[&str]) -> Result<BTreeMap<String, String>, Failure> {
    if files.is_empty() {
        return Ok(BTreeMap::new());
    }
    let mut args = vec!["hash-object", "--no-filters", "--"];
    args.extend_from_slice(files);
    let text = capture(GATE, cmd("git", &args).current_dir(base))?;
    Ok(files
        .iter()
        .map(|rel| (*rel).to_owned())
        .zip(text.lines().map(str::to_owned))
        .collect())
}

/// The object hash of `text`, read from standard input.
fn hash_text(text: &str) -> Result<String, Failure> {
    let start = |error: std::io::Error| Failure::new(GATE, &format!("cannot run git: {error}"));
    let mut child = cmd("git", &["hash-object", "--no-filters", "--stdin"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(start)?;
    if let Some(mut input) = child.stdin.take() {
        input.write_all(text.as_bytes()).map_err(start)?;
    }
    let output = child.wait_with_output().map_err(start)?;
    if !output.status.success() {
        return Err(Failure::new(GATE, "`git hash-object` failed"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}
