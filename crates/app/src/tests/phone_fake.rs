//! A fake phone for host tests: an `AskPhone` over switches, with temp folders as storages.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use tempfile::TempDir;
use wa_api::StorageAccess;

use super::Device;
use crate::phone::{AskPhone, Storage, Volume};

/// One phone: its own storage, and a card that can be put in.
#[derive(Clone)]
pub(crate) struct Phone(Arc<State>);

struct State {
    dir: TempDir,
    access: Mutex<StorageAccess>,
    silent: AtomicBool,
    card: AtomicBool,
    /// How many more answers say "on" before access is taken away.
    on_left: AtomicUsize,
}

impl Phone {
    /// A phone with access on and no card.
    pub(crate) fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("own")).unwrap();
        Self(Arc::new(State {
            dir,
            access: Mutex::new(StorageAccess::On),
            silent: AtomicBool::new(false),
            card: AtomicBool::new(false),
            on_left: AtomicUsize::new(usize::MAX),
        }))
    }

    /// The phone's own storage, resolved.
    pub(crate) fn own(&self) -> PathBuf {
        fs::canonicalize(self.0.dir.path().join("own")).unwrap()
    }

    /// The card's folder.
    pub(crate) fn card(&self) -> PathBuf {
        fs::canonicalize(self.0.dir.path()).unwrap().join("card")
    }

    /// Makes `names` (joined by `/`) in the phone's own storage; answers its path as text.
    pub(crate) fn folder(&self, names: &str) -> String {
        let path = self.own().join(names);
        fs::create_dir_all(&path).unwrap();
        text(&path)
    }

    /// Switches "All files access".
    pub(crate) fn set(&self, access: StorageAccess) {
        *self.0.access.lock().unwrap() = access;
        self.0.on_left.store(usize::MAX, Ordering::SeqCst);
    }

    /// Access is taken away after `answers` more answers.
    pub(crate) fn revoke_after(&self, answers: usize) {
        self.0.on_left.store(answers, Ordering::SeqCst);
    }

    /// Whether the phone stops answering.
    pub(crate) fn silence(&self, on: bool) {
        self.0.silent.store(on, Ordering::SeqCst);
    }

    /// Puts the card in, or takes it out of the phone and off the disk.
    pub(crate) fn card_in(&self, on: bool) {
        let card = self.0.dir.path().join("card");
        let away = self.0.dir.path().join("card-in-a-drawer");
        let (from, to) = if on { (away, card) } else { (card, away) };
        if fs::rename(from, &to).is_err() && on {
            fs::create_dir_all(&to).unwrap();
        }
        self.0.card.store(on, Ordering::SeqCst);
    }

    /// Gives `device` this phone, as the shell does on Android.
    pub(crate) fn hand_to(&self, device: &Device) {
        assert!(device.manager.phone.set(self.ask()).is_ok(), "once");
    }

    /// How the app asks this phone.
    pub(crate) fn ask(&self) -> AskPhone {
        let state = Arc::clone(&self.0);
        Arc::new(move || state.answer())
    }
}

impl State {
    fn answer(&self) -> Option<Storage> {
        if self.silent.load(Ordering::SeqCst) {
            return None;
        }
        let left = self.on_left.load(Ordering::SeqCst);
        if left != usize::MAX {
            if left == 0 {
                *self.access.lock().unwrap() = StorageAccess::Off;
            }
            self.on_left.store(left.saturating_sub(1), Ordering::SeqCst);
        }
        let dir = self.dir.path();
        let mut volumes = vec![Volume {
            path: dir.join("own"),
            name: "Internal storage".to_owned(),
            removable: false,
        }];
        if self.card.load(Ordering::SeqCst) {
            volumes.push(Volume {
                path: dir.join("card"),
                name: "SD card".to_owned(),
                removable: true,
            });
        }
        Some(Storage {
            access: *self.access.lock().unwrap(),
            volumes,
        })
    }
}

/// A path as the calls carry it.
pub(crate) fn text(path: &Path) -> String {
    path.to_str().unwrap().to_owned()
}
