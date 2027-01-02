//! Whether another device's vault is still being copied into a folder by a sync tool.

use std::fs;
use std::io;
use std::path::Path;

use crate::error::SyncError;
use crate::layout;
use crate::versioned::{FORMAT_DIR, FORMAT3_DIR};

/// Whether `root` holds anything of a vault while its `header` (a place path) is missing.
///
/// Everything in `v2/` and `v3/` counts: files of any key generation, a sync tool's hidden
/// temporary files, even an empty folder, since a tool may make the folders first. What does
/// not count is what a first upload of ours that was cut short can leave before the header:
/// the folders on the way to it and our own temporary file.
pub(super) fn copied(root: &Path, header: &str) -> Result<bool, SyncError> {
    if exists(&layout::local_file(root, header))? {
        return Ok(false);
    }
    if holds_more(&root.join(FORMAT_DIR), |_folder| false)? {
        return Ok(true);
    }
    let generations = root.join(FORMAT3_DIR);
    if holds_more(&generations, layout::is_generation)? {
        return Ok(true);
    }
    for name in names(&generations)? {
        if layout::is_generation(&name) && holds_more(&generations.join(name), |_folder| false)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Whether `folder` holds an entry that is neither `expected` nor our temporary file.
fn holds_more(folder: &Path, expected: impl Fn(&str) -> bool) -> Result<bool, SyncError> {
    let ours = |name: &str| {
        let temp = name.strip_prefix(layout::HEADER);
        temp.is_some_and(|rest| rest.starts_with(".tmp-"))
    };
    let found = names(folder)?;
    Ok(found.iter().any(|name| !expected(name) && !ours(name)))
}

/// The names in `folder`, hidden ones too; none if it is missing.
fn names(folder: &Path) -> Result<Vec<String>, SyncError> {
    let failed = |err| SyncError::io(folder, err);
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(err) => return Err(failed(err)),
    };
    entries
        .map(|entry| {
            let name = entry.map_err(failed)?.file_name();
            Ok(name.to_string_lossy().into_owned())
        })
        .collect()
}

/// Whether anything is at `file`; what cannot be looked at is an error.
fn exists(file: &Path) -> Result<bool, SyncError> {
    match fs::symlink_metadata(file) {
        Ok(_meta) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(SyncError::io(file, err)),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use wa_vault::fsx::write_atomic;

    use super::copied;
    use crate::testkit::page;

    const GENERATION: &str = "v3/0123456789abcdefghjkmnpqrs";

    /// Whether a place with these files (a name ending in `/` is a folder) is half copied.
    fn half(header: &str, files: &[&str]) -> bool {
        let dir = tempfile::tempdir().unwrap();
        for file in files {
            if let Some(folder) = file.strip_suffix('/') {
                fs::create_dir_all(dir.path().join(folder)).unwrap();
            } else {
                write_atomic(&dir.path().join(file), b"x").unwrap();
            }
        }
        copied(dir.path(), header).unwrap()
    }

    #[test]
    fn anything_of_a_vault_without_its_header_is_half_copied() {
        let one = format!("v2/{}", page(1));
        let hidden = "v2/pages/.syncthing.0123.wa.tmp";
        let rekeyed = format!("{GENERATION}/{}", page(1));
        let folder = format!("{GENERATION}/pages/");
        for header in ["v2/vault.json", "v3/vault.json"] {
            for file in [&one, hidden, "v2/pages/", "v2/.syncthing.vault.json.tmp"] {
                assert!(half(header, &[file]), "{header}: {file}");
            }
            assert!(half(header, &[&rekeyed]) && half(header, &[&folder]));
        }
        assert!(half("v2/vault.json", &["v3/vault.json"]), "another format");
    }

    #[test]
    fn an_empty_place_a_whole_one_and_a_cut_claim_of_ours_are_not() {
        let one = format!("v2/{}", page(1));
        let generation = format!("{GENERATION}/");
        let later = format!("{GENERATION}/vault.json");
        assert!(!half("v2/vault.json", &[]));
        assert!(!half("v2/vault.json", &["notes/", ".stfolder/", "a.txt"]));
        assert!(!half("v2/vault.json", &[&one, "v2/vault.json"]));
        assert!(!half("v2/vault.json", &["v2/vault.json.tmp-new"]));
        assert!(!half(&later, &[&generation]));
        assert!(!half(&later, &[&format!("{later}.tmp-new")]));
    }
}
