//! `folder.browse` and `folder.make`: folder names only, never file names.

use std::fs;
use std::io;
use std::path::Path;

use wa_api::{FolderEntry, FolderSigns, FolderStep, FolderView};
use wa_sync::{FORMAT_DIR, FORMAT3_DIR};
use wa_vault::HEADER_FILE;

use super::places::{NOT_THERE, OUTSIDE, Spot, closed, locate};
use super::{AskPhone, Volume, looked};
use crate::error::AppError;
use crate::session::{SessionManager, outside_path};

/// What the list of storages is called.
const THIS_PHONE: &str = "This phone";
/// Why a folder cannot be listed.
const UNREADABLE: &str = "this folder cannot be read";
/// Why a new folder's name is refused.
const BAD_NAME: &str = "choose a shorter or simpler name: it cannot start or end with a \
     dot, or hold / \\ : * ? \" < > |";
/// Why a new folder is refused when its name is taken.
const TAKEN: &str = "a folder with this name is already there";
/// Why a new folder could not be made.
const NOT_MADE: &str = "the folder could not be made";
/// The longest name Android's disks take, in bytes.
const NAME_BYTES: usize = 200;

/// The phone to ask; a computer has none.
fn phone(manager: &SessionManager) -> Result<&AskPhone, AppError> {
    manager
        .phone
        .get()
        .ok_or_else(|| AppError::unsupported("folders are chosen this way only on a phone"))
}

/// `folder.browse`: one folder of shared storage, or the top.
pub(super) fn browse(manager: &SessionManager, path: Option<&str>) -> Result<FolderView, AppError> {
    looked(phone(manager)?, |volumes| match (path, volumes) {
        (Some(path), _) => view(volumes, &spot(manager, volumes, path)?),
        (None, [only]) => view(volumes, &spot_at(volumes, &only.path)?),
        (None, []) => Err(AppError::invalid(NOT_THERE)),
        (None, _) => Ok(storages(volumes)),
    })
}

/// `folder.make`: the new folder `name` in `inside`, and what is in it.
pub(super) fn make(
    manager: &SessionManager,
    inside: &str,
    name: &str,
) -> Result<FolderView, AppError> {
    looked(phone(manager)?, |volumes| {
        let parent = spot(manager, volumes, inside)?;
        let name = checked(name)?;
        if !parent.path.is_dir() {
            return Err(AppError::invalid(NOT_THERE));
        }
        let folder = parent.path.join(name);
        let made = spot_at(volumes, &folder)?;
        fs::DirBuilder::new().create(&folder).map_err(|err| {
            let taken = err.kind() == io::ErrorKind::AlreadyExists;
            AppError::invalid(if taken { TAKEN } else { NOT_MADE })
        })?;
        view(volumes, &made)
    })
}

/// `name` trimmed, if a folder may be called so.
fn checked(name: &str) -> Result<&str, AppError> {
    let name = name.trim();
    let forbidden = |c: char| c.is_control() || "/\\:*?\"<>|".contains(c);
    let bad = name.is_empty()
        || name.len() > NAME_BYTES
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || name.contains(forbidden);
    if bad {
        return Err(AppError::invalid(BAD_NAME));
    }
    Ok(name)
}

/// The place a path from the UI names.
fn spot<'a>(
    manager: &SessionManager,
    volumes: &'a [Volume],
    path: &str,
) -> Result<Spot<'a>, AppError> {
    spot_at(volumes, &outside_path(manager, path)?)
}

fn spot_at<'a>(volumes: &'a [Volume], path: &Path) -> Result<Spot<'a>, AppError> {
    locate(volumes, path).ok_or_else(|| AppError::invalid(OUTSIDE))
}

fn view(volumes: &[Volume], spot: &Spot<'_>) -> Result<FolderView, AppError> {
    let (folders, empty) = inside(spot)?;
    let mut above = way(volumes, spot);
    let here = above.pop().ok_or(AppError::Malformed)?;
    Ok(FolderView {
        here,
        above,
        usable: spot.usable(),
        empty,
        signs: signs(&spot.path, spot.below.len()),
        folders,
    })
}

/// The steps from the top down to `spot`, itself last.
fn way(volumes: &[Volume], spot: &Spot<'_>) -> Vec<FolderStep> {
    let mut steps = Vec::new();
    if volumes.len() > 1 {
        steps.push(list_step());
    }
    let mut folder = spot.path.as_path();
    let mut down: Vec<FolderStep> = Vec::new();
    for name in spot.below.iter().rev() {
        down.push(step(name.clone(), folder));
        folder = folder.parent().unwrap_or(folder);
    }
    steps.push(step(spot.volume.name.clone(), folder));
    steps.extend(down.into_iter().rev());
    steps
}

fn step(name: String, path: &Path) -> FolderStep {
    FolderStep {
        name,
        path: path.to_str().map(str::to_owned),
    }
}

fn list_step() -> FolderStep {
    FolderStep {
        name: THIS_PHONE.to_owned(),
        path: None,
    }
}

/// The list of storages, shown when a card is in.
fn storages(volumes: &[Volume]) -> FolderView {
    let folders = volumes.iter().filter_map(|volume| {
        let path = crate::export::resolved(&volume.path);
        Some(FolderEntry {
            name: volume.name.clone(),
            signs: signs(&path, 0),
            path: path.to_str()?.to_owned(),
        })
    });
    FolderView {
        here: list_step(),
        above: Vec::new(),
        usable: false,
        empty: false,
        signs: FolderSigns::default(),
        folders: folders.collect(),
    }
}

/// The folders in `spot` that may be shown, by name, and whether nothing but hidden entries
/// is in it. Links are not followed.
fn inside(spot: &Spot<'_>) -> Result<(Vec<FolderEntry>, bool), AppError> {
    let failed = |err: io::Error| {
        let gone = err.kind() == io::ErrorKind::NotFound;
        AppError::invalid(if gone { NOT_THERE } else { UNREADABLE })
    };
    let mut folders = Vec::new();
    let mut empty = true;
    for entry in fs::read_dir(&spot.path).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let name = entry.file_name();
        if name.as_encoded_bytes().starts_with(b".") {
            continue;
        }
        empty = false;
        let path = entry.path();
        let (Some(name), Some(text)) = (name.to_str(), path.to_str()) else {
            continue;
        };
        let mut below = spot.below.clone();
        below.push(name.to_owned());
        if entry.file_type().is_ok_and(|kind| kind.is_dir()) && !closed(&below) {
            folders.push(FolderEntry {
                name: name.to_owned(),
                path: text.to_owned(),
                signs: signs(&path, below.len()),
            });
        }
    }
    folders.sort_by_cached_key(|folder| (folder.name.to_lowercase(), folder.name.clone()));
    Ok((folders, empty))
}

/// What `folder`, `depth` folders below the top of its storage, shows of itself; links are
/// not followed. Syncthing keeps a folder in step if its marker is there or anywhere above.
fn signs(folder: &Path, depth: usize) -> FolderSigns {
    let found = |path: &Path| fs::symlink_metadata(path).ok();
    let vault = [FORMAT_DIR, FORMAT3_DIR].iter().any(|format| {
        let format = folder.join(format);
        found(&format).is_some_and(|it| it.is_dir())
            && found(&format.join(HEADER_FILE)).is_some_and(|it| it.is_file())
    });
    let marked = |kept: &Path| found(&kept.join(".stfolder")).is_some_and(|it| !it.is_symlink());
    FolderSigns {
        vault,
        syncthing: folder.ancestors().take(depth + 1).any(marked),
    }
}
