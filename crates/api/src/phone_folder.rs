//! Choosing a sync folder on the phone (Android, ADR 0042): the "all files access" it needs,
//! and looking through the folders of shared storage. Folder names only, never file names.

use serde::{Deserialize, Serialize};

use crate::Call;

/// Whether the app may use the phone's shared storage.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageAccess {
    /// A computer: folders need no permission, and the calls of this file are not used.
    NotNeeded,
    /// Android 10: it has no such permission, so a folder cannot be used there.
    TooOld,
    /// "All files access" is off.
    Off,
    /// "All files access" is on.
    On,
}

/// Asks whether shared storage may be used. Never asks the writer for anything.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetStorageAccess;

impl Call for GetStorageAccess {
    const NAME: &'static str = "folder.access";
    type Reply = StorageAccess;
}

/// Opens Android's "All files access" screen for this app. Answers as soon as it is open;
/// what the writer chose there is seen with [`GetStorageAccess`] on the way back.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AskStorageAccess;

impl Call for AskStorageAccess {
    const NAME: &'static str = "folder.ask_access";
    type Reply = ();
}

/// Looks into a folder of shared storage. `None`: the top, which is the phone's own storage,
/// or the list of storages when a memory card is in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowseFolders {
    /// The folder's full path, as an earlier answer gave it.
    pub path: Option<String>,
}

impl Call for BrowseFolders {
    const NAME: &'static str = "folder.browse";
    type Reply = FolderView;
}

/// Makes the folder `name` inside `inside` and looks into it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MakeFolder {
    /// The full path of the folder it goes into.
    pub inside: String,
    /// The new folder's name.
    pub name: String,
}

impl Call for MakeFolder {
    const NAME: &'static str = "folder.make";
    type Reply = FolderView;
}

/// What is in one folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderView {
    /// This folder; `here.path` is `None` for the list of storages.
    pub here: FolderStep,
    /// The folders above it, the outermost first. Empty at the top.
    pub above: Vec<FolderStep>,
    /// Whether sync may use this folder itself (not the top of the phone's storage).
    pub usable: bool,
    /// Whether nothing is in it but hidden files, such as a sync tool's own.
    pub empty: bool,
    /// What is known of it.
    pub signs: FolderSigns,
    /// The folders in it, by name; hidden ones and those Android closes to apps left out.
    pub folders: Vec<FolderEntry>,
}

/// A folder on the way down.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderStep {
    /// Its name as the writer knows it.
    pub name: String,
    /// Its full path; `None` for the list of storages.
    pub path: Option<String>,
}

/// A folder inside the one looked at.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderEntry {
    /// Its name.
    pub name: String,
    /// Its full path.
    pub path: String,
    /// What is known of it.
    pub signs: FolderSigns,
}

/// What tells one folder from another while choosing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FolderSigns {
    /// A vault is in it.
    pub vault: bool,
    /// Syncthing keeps it in step: it, or a folder above it, holds the
    /// marker `.stfolder`.
    pub syncthing: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::StorageAccess;

    #[test]
    fn access_has_stable_wire_names() {
        let all = [
            (StorageAccess::NotNeeded, "not_needed"),
            (StorageAccess::TooOld, "too_old"),
            (StorageAccess::Off, "off"),
            (StorageAccess::On, "on"),
        ];
        for (access, name) in all {
            assert_eq!(serde_json::to_value(access).unwrap(), json!(name));
        }
    }
}
