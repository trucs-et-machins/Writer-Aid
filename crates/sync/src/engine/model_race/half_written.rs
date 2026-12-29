//! What the engine does if a remote holds half a file, as after an upload cut in the middle
//! by a server that writes in place. The WebDAV remote never leaves one (ADR 0041): it
//! uploads aside and moves in. These tests state what happens to a place that has one anyway.

use crate::layout::HEADER;
use crate::testkit::{DAMAGED, Replica, page};
use crate::{MemoryRemote, SyncError};

/// Two devices that agree on a page saying "first".
fn synced() -> (tempfile::TempDir, [Replica; 2], MemoryRemote) {
    let dir = tempfile::tempdir().unwrap();
    let mut devices = ["a", "b"].map(|name| Replica::new(dir.path(), name));
    let mut remote = MemoryRemote::new();
    devices[0].edit(&page(1), "first");
    for device in &mut devices {
        device.settle(&mut remote);
    }
    (dir, devices, remote)
}

#[test]
fn the_sender_of_half_a_page_sends_it_whole_in_its_next_round() {
    let (_dir, [mut a, mut b], mut remote) = synced();
    a.edit(&page(1), "second");
    remote.store(&page(1), DAMAGED);
    a.settle(&mut remote);
    assert_eq!(remote.content(&page(1)), a.read(&page(1)).as_deref());
    b.settle(&mut remote);
    assert_eq!(b.text(&page(1)).as_deref(), Some("second"), "b has it too");
}

#[test]
fn half_a_page_nobody_edited_is_named_every_round_and_repaired_by_the_next_edit() {
    let (_dir, [mut a, mut b], mut remote) = synced();
    remote.store(&page(1), DAMAGED);
    for device in [&mut a, &mut b] {
        for _ in 0..3 {
            let report = device.sync(&mut remote).unwrap();
            assert_eq!(report.failed, [page(1)], "named, and nothing else stops");
            assert!(report.uploaded.is_empty(), "but not repaired");
        }
        let text = device.text(&page(1));
        assert_eq!(text.as_deref(), Some("first"), "never installed");
    }
    assert_eq!(remote.content(&page(1)), Some(DAMAGED), "still there");
    b.edit(&page(1), "second");
    b.settle(&mut remote);
    a.settle(&mut remote);
    assert_eq!(remote.content(&page(1)), b.read(&page(1)).as_deref());
    assert_eq!(a.text(&page(1)).as_deref(), Some("second"), "repaired");
}

#[test]
fn half_a_header_stops_every_device_for_good() {
    let (_dir, [mut a, mut b], mut remote) = synced();
    remote.store(HEADER, DAMAGED);
    a.edit(&page(1), "second");
    a.write(HEADER, b"new passphrase");
    let there = remote.snapshot();
    for device in [&mut a, &mut b] {
        for _ in 0..3 {
            let round = device.sync(&mut remote);
            assert!(matches!(round, Err(SyncError::Refused)), "{round:?}");
        }
    }
    assert_eq!(remote.snapshot(), there, "nothing is sent, no repair");
    assert_eq!(
        a.text(&page(1)).as_deref(),
        Some("second"),
        "a keeps its text"
    );
    assert_eq!(b.read(HEADER).as_deref(), Some(&b"h"[..]), "b its header");
    let whole = a.read(HEADER).unwrap();
    remote.store(HEADER, &whole);
    a.settle(&mut remote);
    b.settle(&mut remote);
    assert_eq!(
        b.text(&page(1)).as_deref(),
        Some("second"),
        "once put right"
    );
}
