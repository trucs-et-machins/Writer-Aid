//! The image files set aside in an older or this `kept/`, found by their names.

use std::fs;
use std::path::{Path, PathBuf};

use wa_domain::Id;

use crate::session::follow::images::image_of_name;

/// The ids of the image files set aside in `kept`.
pub(super) fn kept_ids(kept: &Path) -> Vec<[u8; 16]> {
    let Ok(entries) = fs::read_dir(kept) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let name = entry.ok()?.file_name();
            image_of_name(name.to_str()?).map(|(_kind, id)| id)
        })
        .collect()
}

/// The files set aside in `kept` for the image `id`.
pub(super) fn set_aside(kept: &Path, id: &[u8; 16]) -> Vec<PathBuf> {
    let object = Id::<()>::from_bytes(*id).to_string();
    let Ok(entries) = fs::read_dir(kept) else {
        return Vec::new();
    };
    entries
        .filter_map(|entry| {
            let path = entry.ok()?.path();
            let name = path.file_name()?.to_str()?;
            (image_of_name(name).is_some() && name.contains(&object)).then_some(path)
        })
        .collect()
}
