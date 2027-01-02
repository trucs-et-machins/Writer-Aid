//! Demo answers for a folder on the phone (`?place=phone…`): made-up storages and folders,
//! nothing read or written.
//!
//! States: `phone` (the list), `phone-ask`, `phone-still-off`, `phone-old`, `phone-browse`
//! (inside Sync), `phone-folder` (a good folder), `phone-new` (naming one), `phone-revoked`
//! and `phone-synced`. With `?join=form` the folder holds a vault; `?join=cut` with
//! `phone-revoked` shows lost access while joining. Without those a walk starts at the list
//! of storages: the phone's own and a memory card.

use serde_json::Value;
use wa_api::{
    ApiError, AskStorageAccess, BrowseFolders, Call, FolderEntry, FolderSigns, FolderStep,
    FolderView, GetStorageAccess, MakeFolder, RemoteKind, Request, StorageAccess, SyncNow,
    SyncPhase, SyncProblem, decode_args, encode_reply,
};
use wa_domain::Timestamp;

use super::{Demo, preview};

const PHONE: &str = "/storage/demo";
const CARD: &str = "/storage/card";
const SYNC: &str = "/storage/demo/Sync";
const VAULT: &str = "/storage/demo/Sync/Writer Aid";
/// The folders of the made-up phone.
const FOLDERS: [&str; 7] = [
    "/storage/demo/Documents",
    "/storage/demo/Download",
    SYNC,
    "/storage/demo/Sync/Camera notes",
    VAULT,
    "/storage/card/Books",
    "/storage/card/Music",
];

/// What the demo's phone holds beyond the made-up tree.
#[derive(Debug)]
pub struct Phone {
    /// Whether the fake permission is on.
    access: StorageAccess,
    /// The folder the first look opens instead of the list of storages.
    first: Option<&'static str>,
    /// Folders made in this visit.
    made: Vec<String>,
}

impl Phone {
    /// The phone as `place` starts it.
    pub fn starting(place: Option<&str>) -> Self {
        let access = match place {
            Some("phone-old") => StorageAccess::TooOld,
            Some("phone-browse" | "phone-folder" | "phone-new" | "phone-synced") => {
                StorageAccess::On
            },
            Some(_) | None => StorageAccess::Off,
        };
        let first = match place {
            Some("phone-browse") => Some(SYNC),
            Some("phone-folder" | "phone-new") => Some(VAULT),
            Some(_) | None => None,
        };
        Self {
            access,
            first,
            made: Vec::new(),
        }
    }
}

/// Answers `request` if it is about the phone's folders, or a sync without access; `None`
/// otherwise.
pub fn answer(
    demo: &mut Demo,
    request: &Request,
    now: Timestamp,
) -> Option<Result<Value, ApiError>> {
    let reply = match request.name.as_str() {
        GetStorageAccess::NAME => encode_reply::<GetStorageAccess>(&demo.phone.access),
        AskStorageAccess::NAME => {
            demo.phone.access = StorageAccess::On;
            encode_reply::<AskStorageAccess>(&())
        },
        BrowseFolders::NAME => browse(demo, request),
        MakeFolder::NAME => make(demo, request),
        SyncNow::NAME if demo.sync.problem == Some(SyncProblem::NoAccess) => sync_again(demo, now),
        _ => return None,
    };
    Some(reply)
}

/// A sync that works once the fake access is on again.
fn sync_again(demo: &mut Demo, now: Timestamp) -> Result<Value, ApiError> {
    if demo.phone.access == StorageAccess::On {
        demo.sync.problem = None;
        demo.sync.phase = SyncPhase::Idle;
        demo.sync.pending = 0;
        demo.sync.last_success = Some(now);
        if demo.sync.remote == RemoteKind::Folder && preview().as_deref() == Some("cut") {
            demo.session = wa_api::SessionState::Locked;
        }
    }
    encode_reply::<SyncNow>(&demo.sync)
}

fn browse(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<BrowseFolders>(request)?;
    let first = demo.phone.first.take();
    let path = call.path.or_else(|| first.map(str::to_owned));
    let joining = preview().is_some();
    encode_reply::<BrowseFolders>(&look(path.as_deref(), &demo.phone.made, joining))
}

fn make(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<MakeFolder>(request)?;
    let name = call.name.trim();
    if name.is_empty() || name.starts_with('.') || name.contains('/') {
        return Err(ApiError::Invalid("this name cannot be used".to_owned()));
    }
    let new = format!("{}/{name}", call.inside);
    demo.phone.made.push(new.clone());
    encode_reply::<MakeFolder>(&look(Some(&new), &demo.phone.made, preview().is_some()))
}

/// The folder at `path`; `None` is the list of storages.
fn look(at: Option<&str>, made: &[String], joining: bool) -> FolderView {
    let Some(path) = at else {
        return FolderView {
            here: step(None),
            above: Vec::new(),
            usable: false,
            empty: false,
            signs: FolderSigns::default(),
            folders: [PHONE, CARD].map(|path| entry(path, joining)).into(),
        };
    };
    let inside = |folder: &&str| folder.rsplit_once('/').is_some_and(|(up, _)| up == path);
    let folders: Vec<_> = FOLDERS
        .into_iter()
        .chain(made.iter().map(String::as_str))
        .filter(inside)
        .map(|folder| entry(folder, joining))
        .collect();
    FolderView {
        here: step(Some(path)),
        above: above(path),
        usable: path != PHONE,
        empty: folders.is_empty() && !matches!(path, "/storage/demo/Download"),
        signs: signs(path, joining),
        folders,
    }
}

/// The steps above `path`, the list of storages first.
fn above(path: &str) -> Vec<FolderStep> {
    let mut ups = Vec::new();
    let mut current = path;
    while current != PHONE && current != CARD {
        let Some((up, _)) = current.rsplit_once('/') else {
            break;
        };
        ups.push(step(Some(up)));
        current = up;
    }
    ups.push(step(None));
    ups.reverse();
    ups
}

fn step(path: Option<&str>) -> FolderStep {
    FolderStep {
        name: name(path).to_owned(),
        path: path.map(str::to_owned),
    }
}

fn name(path: Option<&str>) -> &str {
    match path {
        None => "This phone",
        Some(PHONE) => "Phone storage",
        Some(CARD) => "Memory card",
        Some(path) => path.rsplit_once('/').map_or(path, |(_, name)| name),
    }
}

fn entry(path: &str, joining: bool) -> FolderEntry {
    FolderEntry {
        name: name(Some(path)).to_owned(),
        path: path.to_owned(),
        signs: signs(path, joining),
    }
}

/// Syncthing keeps `Sync` and what is in it; a joining phone finds the vault there.
fn signs(path: &str, joining: bool) -> FolderSigns {
    FolderSigns {
        vault: joining && path == VAULT,
        syncthing: path.starts_with(SYNC),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::StorageAccess;

    use super::{PHONE, Phone, SYNC, VAULT, look};

    #[test]
    fn the_tree_can_be_walked_up_and_down() {
        let top = look(None, &[], false);
        assert_eq!(top.folders.len(), 2, "two storages");
        assert!(!top.usable);
        let vault = look(Some(VAULT), &[], true);
        assert!(vault.usable && vault.signs.vault && vault.signs.syncthing);
        let steps: Vec<_> = vault.above.iter().map(|step| &*step.name).collect();
        assert_eq!(steps, ["This phone", "Phone storage", "Sync"]);
        assert!(
            !look(Some(PHONE), &[], false).usable,
            "the top of a storage"
        );
        assert_eq!(look(Some(SYNC), &[], false).folders.len(), 2);
    }

    #[test]
    fn each_state_starts_with_its_access() {
        let access = |place| Phone::starting(Some(place)).access;
        assert_eq!(access("phone-ask"), StorageAccess::Off);
        assert_eq!(access("phone-old"), StorageAccess::TooOld);
        assert_eq!(access("phone-browse"), StorageAccess::On);
    }
}
