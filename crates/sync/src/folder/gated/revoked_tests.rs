//! Access taken away as Android does it: files this app did not write disappear from the
//! folder, with no error. A round must then say so and change nothing it should not.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use super::phone::{App, Off, Phone, files};
use crate::testkit::{Replica, page};
use crate::{FolderRemote, SyncError, Versioned};

/// A phone and a computer sharing a folder. The computer has since changed page 1 and added
/// page 2; the phone has a new page 3 to send.
struct World {
    dir: tempfile::TempDir,
    app: Replica,
    computer: Replica,
    folder: Versioned<FolderRemote>,
    phone: Arc<Mutex<Phone>>,
}

fn world() -> World {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("shared");
    fs::create_dir_all(&root).unwrap();
    let phone = Arc::new(Mutex::new(Phone {
        root: root.clone(),
        hidden: dir.path().join("hidden"),
        ours: BTreeSet::new(),
        closed: false,
        off: None,
        answers: 0,
        calls: 0,
    }));
    let mut app = Replica::new(dir.path(), "phone");
    let mut computer = Replica::new(dir.path(), "computer");
    let mut folder = Versioned::new(FolderRemote::new(&root));
    app.edit(&page(1), "first");
    app.settle(&mut App::new(&phone));
    computer.settle(&mut folder);
    computer.edit(&page(1), "second");
    computer.edit(&page(2), "theirs");
    computer.settle(&mut folder);
    phone
        .lock()
        .unwrap()
        .ours
        .remove(&PathBuf::from(format!("v2/{}", page(1))));
    app.edit(&page(3), "new here");
    World {
        dir,
        app,
        computer,
        folder,
        phone,
    }
}

/// One phone round with access taken away at `off`; whether it failed for that. Then access
/// comes back, and both devices must end up alike with nothing lost and no copy.
fn revoked(off: Off) -> bool {
    let mut world = world();
    let shared = world.dir.path().join("shared");
    let before = files(&shared);
    {
        let mut phone = world.phone.lock().unwrap();
        (phone.off, phone.answers, phone.calls) = (Some(off), 0, 0);
    }
    let round = world.app.sync(&mut App::new(&world.phone));
    let stopped = matches!(round, Err(SyncError::NoAccess));
    assert!(stopped || round.is_ok(), "{off:?}: {round:?}");
    world.phone.lock().unwrap().open();
    let after = files(&shared);
    for (path, bytes) in &before {
        assert_eq!(
            after.get(path),
            Some(bytes),
            "{off:?}: the folder lost {path:?}"
        );
    }
    let first = world.app.text(&page(1));
    assert!(
        matches!(first.as_deref(), Some("first" | "second")),
        "{off:?}"
    );
    world.app.restart();
    world.app.settle(&mut App::new(&world.phone));
    world.computer.settle(&mut world.folder);
    assert_eq!(world.app.files(), world.computer.files(), "{off:?}");
    for (n, text) in [(1, "second"), (2, "theirs"), (3, "new here")] {
        assert_eq!(world.app.text(&page(n)).as_deref(), Some(text), "{off:?}");
    }
    let copies = (&world.app.kept.versions, &world.computer.kept.versions);
    assert!(
        copies.0.is_empty() && copies.1.is_empty(),
        "{off:?}: {copies:?}"
    );
    let shared_paths = files(&shared).into_keys();
    for path in shared_paths {
        let name = path.to_string_lossy();
        assert!(
            name.ends_with(".wa") || name.ends_with("vault.json"),
            "{name}"
        );
    }
    stopped
}

#[test]
fn off_before_or_during_the_listing_is_no_access() {
    for off in [Off::Answered(0), Off::Answered(1)] {
        assert!(revoked(off), "{off:?}");
    }
}

#[test]
fn off_between_the_listing_and_the_first_get_is_no_access() {
    assert!(revoked(Off::Answered(2)));
    assert!(revoked(Off::Call(1)));
}

#[test]
fn off_at_any_call_stops_the_round_or_changes_nothing_wrongly() {
    let stopped: Vec<bool> = (0..8).map(|n| revoked(Off::Call(n))).collect();
    assert!(stopped[..4].iter().all(|it| *it), "mid-round: {stopped:?}");
    assert!(!stopped[7], "past the last call: {stopped:?}");
}
