//! The shared folder of a phone as the app sees it, and a remote that can lose it.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::{Gate, GatedFolder};
use crate::{Expect, Remote, RemoteEntry, SyncError, Versioned};

/// When access is taken away.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Off {
    /// Just after the gate gave its answer `n` (0: before any; the listing asks 1 and 2).
    Answered(usize),
    /// Before call `n` of the remote (0 is the listing).
    Call(usize),
}

/// The shared folder as the phone sees it.
#[derive(Debug)]
pub(super) struct Phone {
    pub(super) root: PathBuf,
    /// Where hidden files wait.
    pub(super) hidden: PathBuf,
    /// The place paths this app wrote.
    pub(super) ours: BTreeSet<PathBuf>,
    pub(super) closed: bool,
    pub(super) off: Option<Off>,
    pub(super) answers: usize,
    pub(super) calls: usize,
}

impl Phone {
    fn close(&mut self) {
        self.closed = true;
        for (path, _) in files(&self.root) {
            if !self.ours.contains(&path) {
                move_file(&self.root.join(&path), &self.hidden.join(&path));
            }
        }
    }

    pub(super) fn open(&mut self) {
        (self.closed, self.off) = (false, None);
        for (path, _) in files(&self.hidden) {
            let back = self.root.join(&path);
            assert!(!back.exists(), "wrote over a hidden file");
            move_file(&self.hidden.join(&path), &back);
        }
    }

    fn answer(&mut self) -> Gate {
        if self.off == Some(Off::Answered(0)) {
            self.close();
        }
        let answer = if self.closed {
            Gate::Closed
        } else {
            Gate::Open
        };
        self.answers += 1;
        if self.off == Some(Off::Answered(self.answers)) {
            self.close();
        }
        answer
    }
}

fn move_file(from: &Path, to: &Path) {
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::rename(from, to).unwrap();
}

/// Every file below `root`, by relative path.
pub(super) fn files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.path().is_dir() {
                folders.push(entry.path());
            } else {
                let path = entry.path().strip_prefix(root).unwrap().to_path_buf();
                found.insert(path, fs::read(entry.path()).unwrap());
            }
        }
    }
    found
}

/// The phone's remote: counts calls, and notes what the app wrote.
pub(super) struct App {
    gated: GatedFolder,
    phone: Arc<Mutex<Phone>>,
}

impl App {
    pub(super) fn new(phone: &Arc<Mutex<Phone>>) -> Versioned<Self> {
        let asked = Arc::clone(phone);
        let root = phone.lock().unwrap().root.clone();
        let gate = Box::new(move || asked.lock().unwrap().answer());
        Versioned::new(Self {
            gated: GatedFolder::new(root, gate),
            phone: Arc::clone(phone),
        })
    }

    fn call(&self) {
        let mut phone = self.phone.lock().unwrap();
        if phone.off == Some(Off::Call(phone.calls)) {
            phone.close();
        }
        phone.calls += 1;
    }

    /// Notes a file the app wrote, which stays visible without access.
    fn wrote(&self, path: &str, done: bool) {
        if done {
            self.phone.lock().unwrap().ours.insert(path.into());
        }
    }
}

impl Remote for App {
    fn list(&mut self) -> Result<Vec<RemoteEntry>, SyncError> {
        self.call();
        self.gated.list()
    }

    fn get(&mut self, path: &str) -> Result<(Vec<u8>, String), SyncError> {
        self.call();
        self.gated.get(path)
    }

    fn put(&mut self, path: &str, bytes: &[u8], expect: &Expect) -> Result<String, SyncError> {
        self.call();
        let put = self.gated.put(path, bytes, expect);
        self.wrote(path, put.is_ok());
        put
    }

    fn delete(&mut self, path: &str, rev: &str) -> Result<(), SyncError> {
        self.call();
        self.gated.delete(path, rev)
    }
}
