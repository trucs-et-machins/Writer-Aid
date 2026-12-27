//! Damaged sealed files (ADR 0030): a file that does not open is kept unchanged and counted
//! as unreadable, the other captures are filed, and junk names in the folder are ignored.

use std::fs;
use std::path::{Path, PathBuf};

use wa_api::SealedInbox;
use wa_domain::PageId;
use wa_vault::{INBOX_SEALED_MAX, fsx};

use super::join::unlock;
use super::sealed::{inbox_dir, lock, seal, seal_next, titles, waiting, was_files};
use super::{Device, PASSPHRASE};

/// How a sealed file is damaged before the unlock.
#[derive(Clone, Copy)]
enum Damage {
    Flipped,
    Cut,
    Renamed,
    Empty,
    Oversized,
}

/// The damaged bytes and the path the file ends up at.
fn damage(device: &Device, victim: &Path, bytes: &[u8], kind: Damage) -> (PathBuf, Vec<u8>) {
    match kind {
        Damage::Flipped => {
            let mut content = bytes.to_vec();
            let middle = content.len() / 2;
            content[middle] ^= 0xFF;
            (victim.to_path_buf(), content)
        },
        Damage::Cut => (victim.to_path_buf(), bytes[..bytes.len() / 2].to_vec()),
        Damage::Renamed => {
            let other = PageId::from_bytes([0xEE; 16]);
            let path = inbox_dir(device).join(format!("{other}.was"));
            (path, bytes.to_vec())
        },
        Damage::Empty => (victim.to_path_buf(), Vec::new()),
        Damage::Oversized => {
            let mut content = bytes.to_vec();
            content.resize(INBOX_SEALED_MAX + 1, 0);
            (victim.to_path_buf(), content)
        },
    }
}

/// Seals a good capture, a victim and another good one, damages the victim, then unlocks.
fn unlock_with_damage(kind: Damage) {
    let (device, _words) = Device::created();
    lock(&device);
    seal_next(&device, "Good before").unwrap();
    let before = was_files(&device);
    seal_next(&device, "Victim text\nsecond line").unwrap();
    let victim = was_files(&device)
        .into_iter()
        .find(|file| !before.contains(file))
        .unwrap();
    let bytes = fs::read(&victim).unwrap();
    seal_next(&device, "Good after").unwrap();
    let (path, content) = damage(&device, &victim, &bytes, kind);
    fs::remove_file(&victim).unwrap();
    fsx::write_atomic(&path, &content).unwrap();
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(
        titles(&device),
        ["Good after", "Good before"],
        "others filed"
    );
    assert_eq!(waiting(&device).unreadable, 1, "counted as unreadable");
    assert_eq!(
        was_files(&device),
        std::slice::from_ref(&path),
        "kept, nothing deleted"
    );
    assert_eq!(fs::read(&path).unwrap(), content, "unchanged");
}

#[test]
fn a_flipped_sealed_file_is_kept_and_the_others_are_filed() {
    unlock_with_damage(Damage::Flipped);
}

#[test]
fn a_truncated_sealed_file_is_kept_and_the_others_are_filed() {
    unlock_with_damage(Damage::Cut);
}

#[test]
fn a_renamed_sealed_file_is_kept_under_its_new_name() {
    unlock_with_damage(Damage::Renamed);
}

#[test]
fn an_empty_sealed_file_is_kept() {
    unlock_with_damage(Damage::Empty);
}

#[test]
fn an_oversized_sealed_file_is_kept() {
    unlock_with_damage(Damage::Oversized);
}

#[test]
fn junk_names_in_the_inbox_folder_are_ignored() {
    let (device, _words) = Device::created();
    lock(&device);
    seal(&device, "Real capture").unwrap();
    let dir = inbox_dir(&device);
    let junk = [
        "notes.txt",
        ".DS_Store",
        "Thumbs.db",
        "readme",
        "capture.was.part",
        "page.wa",
    ];
    let mut written = Vec::new();
    for name in junk {
        let path = dir.join(name);
        fsx::write_atomic(&path, b"not a capture").unwrap();
        written.push(path);
    }
    unlock(&device, PASSPHRASE).unwrap();
    assert_eq!(titles(&device), ["Real capture"]);
    assert_eq!(
        waiting(&device),
        SealedInbox {
            ready: true,
            waiting: 0,
            unreadable: 0,
            damaged: 0,
        }
    );
    for path in written {
        let bytes = fs::read(&path).unwrap();
        assert_eq!(
            bytes,
            b"not a capture".to_vec(),
            "{} left alone",
            path.display()
        );
    }
}
