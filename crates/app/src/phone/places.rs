//! Where in a phone's shared storage a folder may be: inside a storage, never hidden, never
//! where Android closes folders to other apps. Android's disks ignore case, so names are
//! compared that way.

use std::path::{Component, Path, PathBuf};

use super::{AskPhone, Volume, looked};
use crate::error::AppError;
use crate::export;
use crate::session::{SessionManager, outside_path};

/// Why a folder outside the storages, or one the phone keeps for itself, is refused.
pub(super) const OUTSIDE: &str =
    "that folder cannot be used. Choose one in the phone's storage or on a memory card";
/// Why a folder that is not there is refused.
pub(super) const NOT_THERE: &str = "that folder does not exist or its drive is not connected";
/// Why the whole storage or the `Android` folder cannot be the sync folder.
const TOO_WIDE: &str =
    "choose a folder inside the phone's storage, not the whole storage or the Android folder";

/// A folder that may be looked at: the storage it is in and the way down from there.
pub(super) struct Spot<'a> {
    /// The storage holding it.
    pub(super) volume: &'a Volume,
    /// The folder, with links and `..` resolved.
    pub(super) path: PathBuf,
    /// The folder names from the top of the storage down to it.
    pub(super) below: Vec<String>,
}

impl Spot<'_> {
    /// Whether sync may use this folder itself. The top of the phone's own storage is too
    /// much for Syncthing to share; the top of a card is not.
    pub(super) fn usable(&self) -> bool {
        match self.below.as_slice() {
            [] => self.volume.removable,
            [only] => !only.eq_ignore_ascii_case("android"),
            _ => true,
        }
    }
}

/// `path` as a place in one of the `volumes`; `None` if it is in none, is hidden, or is
/// closed to apps.
pub(super) fn locate<'a>(volumes: &'a [Volume], path: &Path) -> Option<Spot<'a>> {
    if !path.is_absolute() {
        return None;
    }
    let path = export::resolved(path);
    let inside = volumes.iter().filter_map(|volume| {
        let below = below(&path, &export::resolved(&volume.path))?;
        Some((volume, below))
    });
    let (volume, below) = inside.min_by_key(|(_, below)| below.len())?;
    let hidden = below.iter().any(|name| name.starts_with('.'));
    (!hidden && !closed(&below)).then_some(Spot {
        volume,
        path,
        below,
    })
}

/// Whether Android closes this place to other apps, and deletes ours with the app.
pub(super) fn closed(below: &[String]) -> bool {
    match below {
        [top, second, ..] => {
            let theirs = ["data", "obb"];
            top.eq_ignore_ascii_case("android")
                && theirs.iter().any(|name| second.eq_ignore_ascii_case(name))
        },
        _ => false,
    }
}

/// The names that lead from `root` to `path`, if it is `root` or inside it.
fn below(path: &Path, root: &Path) -> Option<Vec<String>> {
    let name = |part: Component<'_>| part.as_os_str().to_string_lossy().into_owned();
    let mut parts = path.components();
    for wanted in root.components() {
        if name(parts.next()?).to_lowercase() != name(wanted).to_lowercase() {
            return None;
        }
    }
    Some(parts.map(name).collect())
}

/// The folder `path` as a sync folder of this phone. Nothing is looked at while access is
/// off.
pub(crate) fn sync_folder(
    manager: &SessionManager,
    ask: &AskPhone,
    path: &str,
) -> Result<PathBuf, AppError> {
    looked(ask, |volumes| {
        let folder = outside_path(manager, path)?;
        if !folder.is_dir() {
            return Err(AppError::invalid(NOT_THERE));
        }
        let spot = locate(volumes, &folder).ok_or_else(|| AppError::invalid(OUTSIDE))?;
        if !spot.usable() {
            return Err(AppError::invalid(TOO_WIDE));
        }
        Ok(spot.path)
    })
}
