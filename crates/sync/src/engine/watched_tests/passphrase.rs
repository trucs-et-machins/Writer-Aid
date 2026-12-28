//! A passphrase changed on one device only, with real headers of both formats: the retired
//! one opens nothing afterwards, here or on the remote.

use std::path::Path;

use wa_vault::fsx::{read_optional, write_atomic};
use wa_vault::{HEADER_FILE, KdfParams, Profile, SecretString, Vault, rekey};

use super::plain_round;
use crate::MemoryRemote;
use crate::layout::HEADER;
use crate::testkit::Replica;

const FAST: KdfParams = KdfParams::fast_insecure();

fn pass(text: &str) -> SecretString {
    SecretString::from(text)
}

fn header_in(dir: &Path) -> Vec<u8> {
    read_optional(&dir.join(HEADER_FILE)).unwrap().unwrap()
}

/// Which of "old" and "new" open a vault with this header.
fn opened_by(header: &[u8]) -> Vec<&'static str> {
    let dir = tempfile::tempdir().unwrap();
    write_atomic(&dir.path().join(HEADER_FILE), header).unwrap();
    let opens = |text: &&str| Vault::unlock(dir.path(), &pass(text)).is_ok();
    ["old", "new"].into_iter().filter(opens).collect()
}

/// A vault whose passphrase went from "old" to "new", with its header before and after.
fn changed(mut vault: Vault) -> (Vault, Vec<u8>, Vec<u8>) {
    let before = header_in(vault.dir());
    vault.change_passphrase(&pass("new"), FAST).unwrap();
    let after = header_in(vault.dir());
    (vault, before, after)
}

#[test]
fn a_format_2_passphrase_changed_here_only_is_not_joined_by_the_old_one() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("vault");
    let (vault, _words) = Vault::create(&home, &pass("old"), Profile::Synthetic, FAST).unwrap();
    let (_vault, before, after) = changed(vault);
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.write(HEADER, &before);
    plain_round(&mut a, &mut remote, 0, None);
    a.write(HEADER, &after);
    plain_round(&mut a, &mut remote, 0, None);
    assert_eq!(opened_by(remote.content(HEADER).unwrap()), ["new"], "there");
    assert_eq!(opened_by(&a.read(HEADER).unwrap()), ["new"], "here");
}

#[test]
fn a_format_3_header_from_an_old_backup_never_brings_a_retired_passphrase_back() {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("format-2");
    let (old, _words) = Vault::create(&first, &pass("first"), Profile::Synthetic, FAST).unwrap();
    let home = dir.path().join("format-3");
    let (vault, _new_words) = rekey(&old, &home, &pass("old"), FAST).unwrap();
    let (vault, before, after) = changed(vault);
    let mut a = Replica::new(dir.path(), "a");
    let mut remote = MemoryRemote::new();
    a.write(HEADER, &after);
    plain_round(&mut a, &mut remote, 0, Some(&vault));
    a.write(HEADER, &before);
    plain_round(&mut a, &mut remote, 0, Some(&vault));
    assert_eq!(opened_by(remote.content(HEADER).unwrap()), ["new"], "there");
    assert_eq!(opened_by(&a.read(HEADER).unwrap()), ["new"], "here");
}
