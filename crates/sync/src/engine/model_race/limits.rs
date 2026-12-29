//! What a late write can still cost, and why the property test leaves it out. No remote
//! that writes later than it checks can be used without these limits.

use std::collections::BTreeSet;

use super::super::model::DEVICES;
use crate::layout::HEADER;
use crate::testkit::{Key, Replica, page, passphrases};
use crate::{MemoryRemote, Remote as _};

struct Trio {
    _dir: tempfile::TempDir,
    remote: MemoryRemote,
    devices: Vec<Replica>,
}

/// Three devices that agree on a vault opened by "h" and on a page.
fn trio(format_3: bool) -> Trio {
    let dir = tempfile::tempdir().unwrap();
    let mut devices: Vec<Replica> = ["a", "b", "c"]
        .map(|name| Replica::new(dir.path(), name))
        .into();
    devices[0].edit(&page(0), "first");
    let mut remote = MemoryRemote::new();
    for device in &mut devices {
        device.kept.format_3 = format_3;
        device.settle(&mut remote);
    }
    Trio {
        _dir: dir,
        remote,
        devices,
    }
}

impl Trio {
    /// A new passphrase on `device`; answers the header a put of it would send.
    fn change(&self, device: usize, secret: &[u8]) -> Vec<u8> {
        let device = &self.devices[device];
        let header = device.kept.changed(&device.read(HEADER).unwrap(), secret);
        device.write(HEADER, &header);
        header
    }

    fn sync(&mut self, device: usize) {
        self.devices[device].settle(&mut self.remote);
    }

    /// The write `late` lands, everybody syncs; answers the passphrases that open the vault.
    fn open_after(mut self, late: &[u8]) -> BTreeSet<String> {
        self.remote.store(HEADER, late);
        for device in (0..DEVICES).cycle().take(DEVICES * 3) {
            self.sync(device);
        }
        let header = self.remote.content(HEADER).unwrap();
        for device in &self.devices {
            assert_eq!(device.read(HEADER).as_deref(), Some(header), "all agree");
        }
        let entries = passphrases(header).into_iter();
        let entries = entries.map(|it| String::from_utf8(it).unwrap());
        entries.filter(|it| !it.starts_with('-')).collect()
    }
}

fn set<const N: usize>(secrets: [&str; N]) -> BTreeSet<String> {
    secrets.map(str::to_owned).into()
}

/// Two devices change the passphrase at once, and the write of the first lands last.
fn changed_at_once(format_3: bool) -> BTreeSet<String> {
    let mut trio = trio(format_3);
    let late = trio.change(0, b"one");
    trio.change(1, b"two");
    trio.sync(1);
    trio.open_after(&late)
}

/// One device changes it twice, and its first write lands after its second.
fn changed_twice(format_3: bool) -> BTreeSet<String> {
    let mut trio = trio(format_3);
    let late = trio.change(0, b"one");
    trio.change(0, b"two");
    trio.sync(0);
    trio.open_after(&late)
}

#[test]
fn format_3_keeps_every_passphrase_whatever_lands_last() {
    assert_eq!(changed_at_once(true), set(["one", "two"]), "both stay");
    assert_eq!(changed_twice(true), set(["two"]), "the retired one is out");
}

#[test]
fn format_2_loses_one_of_two_passphrases_changed_at_once() {
    assert_eq!(changed_at_once(false), set(["one"]), "two is lost");
}

#[test]
fn format_2_can_lose_a_passphrase_that_only_one_device_changed() {
    assert_eq!(
        changed_twice(false),
        set(["one"]),
        "the retired one is back"
    );
    let mut trio = trio(false);
    trio.change(0, b"one");
    trio.sync(0);
    let merged = b"h,one";
    trio.change(0, b"two");
    trio.sync(0);
    let left = trio.open_after(merged);
    assert_eq!(
        left,
        set(["h", "one"]),
        "a device without a base had merged"
    );
}

#[test]
fn a_text_whose_device_is_lost_before_an_older_write_lands_is_gone() {
    let mut trio = trio(true);
    trio.devices[1].edit(&page(0), "late");
    let late = trio.devices[1].read(&page(0)).unwrap();
    trio.devices[0].edit(&page(0), "newer");
    trio.sync(0);
    let (there, _rev) = trio.remote.get(&page(0)).unwrap();
    assert_eq!(trio.devices[0].read(&page(0)), Some(there), "it was sent");
    trio.devices.remove(0);
    trio.remote.store(&page(0), &late);
    for device in [0, 1, 0, 1] {
        trio.sync(device);
        assert_eq!(trio.devices[device].kept.key, Key::Open, "it could read it");
    }
    let left = trio.remote.snapshot();
    let mut texts = left.iter().filter(|(path, _)| *path != HEADER);
    assert!(
        !texts.any(|(_, bytes)| crate::testkit::text(bytes) == "newer"),
        "no device and no copy holds it"
    );
}
