//! A folder in a phone's shared storage: what a sync tool and our own writes leave there,
//! files cut short, names that differ by case, and changes made while we write.

use std::fs;
use std::io;
use std::path::Path;

use super::{FolderRemote, root_error};
use crate::testkit::{DAMAGED, Replica, page};
use crate::{Expect, MemoryRemote, Remote, RemoteEntry, SyncError, Versioned};
use wa_vault::fsx::write_atomic;

/// A device that synced page 1 to a folder.
fn synced() -> (tempfile::TempDir, Replica, Versioned<FolderRemote>) {
    let dir = tempfile::tempdir().unwrap();
    let shared = dir.path().join("shared");
    fs::create_dir_all(&shared).unwrap();
    let mut remote = Versioned::new(FolderRemote::new(shared));
    let mut a = Replica::new(dir.path(), "a");
    a.edit(&page(1), "first");
    a.settle(&mut remote);
    (dir, a, remote)
}

#[test]
fn what_a_sync_tool_or_a_crash_leaves_is_never_a_vault_file_and_never_deleted() {
    let (dir, mut a, mut remote) = synced();
    let shared = dir.path().join("shared");
    let id = format!("{:026}", 1);
    let tool = "sync-conflict-20260102-030405-ABCDEFG";
    let junk = [
        ".stfolder/marker".to_owned(),
        format!(".stversions/v2/pages/{id}~20260102-030405.wa"),
        ".stignore".to_owned(),
        format!("v2/pages/.syncthing.{id}.wa.tmp"),
        format!("v2/pages/{id}.wa.tmp-write"),
        format!("v2/pages/{id}.wa.tmp-new"),
        format!("v2/pages/{id}.{tool}.wa.tmp-write"),
        format!("v2/pages/{id}.wa.{tool}.tmp-new"),
        "v2/vault.json.tmp-new".to_owned(),
        format!("v2/vault.{tool}.json.tmp-write"),
    ];
    for file in &junk {
        write_atomic(&shared.join(file), DAMAGED).unwrap();
    }
    for _ in 0..3 {
        let report = a.sync(&mut remote).unwrap();
        assert!(report.is_empty() && report.failed.is_empty(), "{report:?}");
    }
    assert_eq!(a.files().len(), 2, "header and page 1");
    assert_eq!(a.kept.versions, []);
    for file in &junk {
        assert_eq!(fs::read(shared.join(file)).unwrap(), DAMAGED, "{file}");
    }
}

#[test]
fn a_page_or_header_cut_short_in_the_folder_replaces_nothing() {
    let (dir, mut a, mut remote) = synced();
    let v2 = dir.path().join("shared/v2");
    write_atomic(&v2.join(page(1)), DAMAGED).unwrap();
    let report = a.sync(&mut remote).unwrap();
    assert_eq!(report.failed, [page(1)]);
    assert_eq!(a.text(&page(1)).as_deref(), Some("first"));
    assert_eq!(fs::read(v2.join(page(1))).unwrap(), DAMAGED);
    write_atomic(&v2.join("vault.json"), DAMAGED).unwrap();
    let refused = a.sync(&mut remote);
    assert!(matches!(refused, Err(SyncError::Refused)), "{refused:?}");
    assert_eq!(a.read("vault.json").as_deref(), Some(&b"h"[..]));
    assert_eq!(fs::read(v2.join("vault.json")).unwrap(), DAMAGED);
}

#[test]
fn a_format_folder_in_other_case_is_never_taken_for_an_empty_synced_place() {
    let (dir, mut a, mut remote) = synced();
    let shared = dir.path().join("shared");
    fs::rename(shared.join("v2"), shared.join("V2")).unwrap();
    let sensitive = !shared.join("v2").exists();
    let round = a.sync(&mut remote);
    if sensitive {
        assert!(matches!(round, Err(SyncError::Vanished)), "{round:?}");
    }
    assert_eq!(a.text(&page(1)).as_deref(), Some("first"));
    assert!(shared.join("V2").join(page(1)).exists());
}

/// A disk that ignores case: a file renamed in case is still found by its old name, and
/// listed by its new one.
struct IgnoresCase(MemoryRemote, String);

impl Remote for IgnoresCase {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, SyncError> {
        let mut listed = self.0.list()?;
        for entry in listed.iter_mut().filter(|entry| entry.path == self.1) {
            entry.path = entry.path.to_uppercase().replace(".WA", ".wa");
        }
        Ok(listed)
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        self.0.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, SyncError> {
        self.0.put(path, bytes, expect)
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        self.0.delete(path, rev)
    }
}

#[test]
fn a_name_in_other_case_is_neither_overwritten_nor_called_synced() {
    let dir = tempfile::tempdir().unwrap();
    let mut a = Replica::new(dir.path(), "a");
    let id = "0123456789abcdefghjkmnpqrs";
    let path = format!("pages/{id}.wa");
    let mut disk = IgnoresCase(MemoryRemote::new(), String::new());
    a.edit(&path, "first");
    a.settle(&mut disk);
    disk.1.clone_from(&path);
    let there = disk.0.snapshot();
    a.edit(&path, "second");
    for _ in 0..2 {
        let report = a.sync(&mut disk).unwrap();
        assert_eq!(
            report.skipped,
            std::slice::from_ref(&path),
            "waits, not synced"
        );
        assert_eq!(report.uploaded, [""; 0]);
    }
    assert_eq!(disk.0.snapshot(), there, "nothing overwritten");
    assert_eq!(a.text(&path).as_deref(), Some("second"));
    disk.1 = "vault.json".to_owned();
    let header = a.sync(&mut disk);
    assert!(header.is_err(), "{header:?}");
    assert_eq!(disk.0.snapshot(), there, "nothing overwritten");
}

#[test]
fn a_file_put_there_while_a_replacement_is_written_is_a_conflict_and_stays() {
    let dir = tempfile::tempdir().unwrap();
    let mut remote = FolderRemote::new(dir.path());
    let path = format!("v2/{}", page(1));
    let rev = remote.put(&path, b"old", &Expect::Absent).unwrap();
    let file = dir.path().join(&path);
    let put = remote.put_watched(&path, b"ours", &Expect::Rev(rev.clone()), || {
        let temp = file.with_extension("theirs");
        write_atomic(&temp, b"theirs").unwrap();
        fs::rename(temp, &file).unwrap();
    });
    assert!(matches!(put, Err(SyncError::Conflict(_))), "{put:?}");
    assert_eq!(fs::read(&file).unwrap(), b"theirs");
    let stale = remote.put_watched(&path, b"ours", &Expect::Rev(rev), || ());
    assert!(matches!(stale, Err(SyncError::Conflict(_))), "{stale:?}");
    let left = fs::read_dir(file.parent().unwrap()).unwrap().count();
    assert_eq!(left, 1, "no temp file");
}

#[test]
fn a_root_whose_mount_is_dead_has_vanished() {
    let root = Path::new("/somewhere");
    for gone in [io::ErrorKind::NotConnected, io::ErrorKind::NotFound] {
        let err = root_error(root, gone.into());
        assert!(matches!(err, SyncError::Vanished), "{err:?}");
    }
    let denied = root_error(root, io::ErrorKind::PermissionDenied.into());
    assert_eq!(denied.to_string(), "cannot access somewhere");
}
