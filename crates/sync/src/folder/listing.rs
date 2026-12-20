//! Listing a folder place: this format's files, every key generation in `v3/`, and the
//! headers of other formats, looked for and never read.

use std::fs;
use std::io;
use std::path::Path;

use wa_vault::fsx::read_optional;

use crate::encode::content_hash;
use crate::error::SyncError;
use crate::layout;
use crate::remote::RemoteEntry;
use crate::versioned::{FORMAT3_DIR, other_folder};

/// Lists the files of `folder`. One that cannot be read is listed as unreadable; a symbolic
/// link, or a `folder` that is one, is skipped.
pub(super) fn collect(
    folder: &Path,
    prefix: &str,
    out: &mut Vec<RemoteEntry>,
) -> Result<(), SyncError> {
    if is_link(folder) {
        return Ok(());
    }
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let is_dir = entry.file_type().map(|kind| kind.is_dir());
        let is_link = entry.file_type().is_ok_and(|kind| kind.is_symlink());
        if name.starts_with('.') || matches!(is_dir, Ok(true)) || is_link {
            continue;
        }
        let path = format!("{prefix}{name}");
        listed(is_dir.and_then(|_| read_optional(&entry.path())), path, out);
    }
    Ok(())
}

/// Whether `path` is a symbolic link, which is never followed.
pub(super) fn is_link(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|meta| meta.is_symlink())
}

/// Lists the file at `path` read as `read`: one that cannot be read as unreadable.
fn listed(read: io::Result<Option<Vec<u8>>>, path: String, out: &mut Vec<RemoteEntry>) {
    match read {
        Ok(Some(bytes)) => out.push(RemoteEntry {
            path,
            rev: content_hash(&bytes),
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            unreadable: false,
        }),
        Ok(None) => {},
        Err(_) => out.push(RemoteEntry::unreadable(path)),
    }
}

/// Whether `file` may be a file, without following a link to one. Only a missing file
/// or another kind of entry rules it out: one that cannot be looked at may be there.
fn plain_file(file: &Path) -> bool {
    match fs::symlink_metadata(file) {
        Ok(meta) => meta.is_file(),
        Err(err) => !matches!(
            err.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
        ),
    }
}

/// Format 3: `v3/vault.json`, and of every key generation in `v3/` its `vault.json` and
/// layout folders.
pub(super) fn generations(folder: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    let prefix = format!("{FORMAT3_DIR}/");
    collect(folder, &prefix, out)?;
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(err) => return Err(SyncError::io(folder, err)),
    };
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(folder, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let real = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !real || !layout::is_generation(&name) {
            continue;
        }
        let header = entry.path().join(layout::HEADER);
        if plain_file(&header) {
            let path = format!("{prefix}{name}/{}", layout::HEADER);
            listed(read_optional(&header), path, out);
        }
        for dir in layout::DIRS {
            let inside = entry.path().join(dir);
            collect(&inside, &format!("{prefix}{name}/{dir}/"), out)?;
        }
    }
    Ok(())
}

/// The headers of other formats: `vault.json` at the root, and in other formats' folders
/// (`v1/`, `v3/`…). Looked for, never read; links are not followed.
pub(super) fn other_formats(root: &Path, out: &mut Vec<RemoteEntry>) -> Result<(), SyncError> {
    if plain_file(&root.join(layout::HEADER)) {
        out.push(RemoteEntry::unreadable(layout::HEADER.to_owned()));
    }
    let entries = fs::read_dir(root).map_err(|err| SyncError::io(root, err))?;
    for entry in entries {
        let entry = entry.map_err(|err| SyncError::io(root, err))?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        let folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
        let listed = name.eq_ignore_ascii_case(FORMAT3_DIR);
        if folder
            && !listed
            && other_folder(&name)
            && plain_file(&entry.path().join(layout::HEADER))
        {
            out.push(RemoteEntry::unreadable(format!(
                "{name}/{}",
                layout::HEADER
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use wa_vault::fsx::write_atomic;

    use crate::Remote as _;
    use crate::folder::FolderRemote;
    use crate::testkit::page;

    #[test]
    fn lists_the_header_of_every_key_generation_in_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let generation = "0123456789abcdefghjkmnpqrs";
        let inside = dir.path().join("v3").join(generation);
        write_atomic(&dir.path().join("v3/vault.json"), b"stub").unwrap();
        write_atomic(&inside.join("vault.json"), b"later").unwrap();
        write_atomic(&inside.join(page(1)), b"page").unwrap();
        write_atomic(&dir.path().join("v3/not-an-id/vault.json"), b"no").unwrap();
        let mut remote = FolderRemote::new(dir.path());
        let paths: BTreeSet<_> = remote.list().unwrap().into_iter().map(|e| e.path).collect();
        let page = format!("v3/{generation}/{}", page(1));
        let want = [
            "v3/vault.json",
            &page,
            &format!("v3/{generation}/vault.json"),
        ];
        assert_eq!(
            paths,
            want.map(str::to_owned).into(),
            "never another folder"
        );
    }
}
