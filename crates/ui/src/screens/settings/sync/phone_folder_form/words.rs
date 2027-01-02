//! The words of the folder form on the phone, and what they depend on.

use wa_api::{FolderSigns, FolderView, StorageAccess};

/// Before Android's settings open.
pub const ASK_INTRO: &str = "Syncthing keeps its files in the phone's shared storage. To read and write there, Writer Aid needs Android's permission “All files access”.";

/// What the permission allows, and what the app does with it.
pub const ASK_FACTS: [&str; 4] = [
    "It lets an app read and change all files in shared storage, such as photos, downloads and documents.",
    "Writer Aid uses only the folder you choose. While you choose, it also reads folder names.",
    "Only encrypted files with random names are written there.",
    "You can turn it off at any time. Sync then stops, and your writing stays on this phone.",
];

/// What to do next.
pub const ASK_NEXT: &str = "Android opens its settings. Turn on “Allow access to manage all files”, then come back. If Writer Aid locked meanwhile, unlock it: you come back to this step.";

/// Said when the writer came back without turning it on.
pub const STILL_OFF: &str = "All files access is still off. Nothing was changed. Turn it on to use a folder, or choose another place.";

/// Said on Android 10.
pub const TOO_OLD: &str =
    "This needs Android 11 or newer. The other places to sync work on this phone.";

/// What "Synced" means with a folder.
pub const SYNCED_MEANS: &str = "“Synced” will mean: the files are in this folder. Syncthing carries them to your other devices.";

/// Which part of the form shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The phone has not answered yet.
    Asking,
    /// The permission is explained; `true` when the writer came back and it is still off.
    Ask(bool),
    /// The phone is too old.
    TooOld,
    /// The folders.
    Browse,
}

/// The step for `access`; `returned` once the writer is back from Android's settings.
pub const fn step(access: Option<StorageAccess>, returned: bool) -> Step {
    match access {
        None => Step::Asking,
        Some(StorageAccess::Off) => Step::Ask(returned),
        Some(StorageAccess::TooOld) => Step::TooOld,
        Some(StorageAccess::On | StorageAccess::NotNeeded) => Step::Browse,
    }
}

/// What is said about the folder looked at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct About {
    /// Sentences, each on its own line.
    pub lines: Vec<&'static str>,
    /// Whether "Use this folder" shows.
    pub use_it: bool,
}

/// What to say of `view`; `joining` on a device without a vault, which needs one there.
pub fn about(view: &FolderView, joining: bool) -> About {
    if !view.usable {
        let line = if view.here.path.is_none() {
            "Open a storage to find your folder."
        } else {
            "To use a folder, open one or make a new one."
        };
        return About {
            lines: vec![line],
            use_it: false,
        };
    }
    let first = match (view.signs.vault, joining, view.empty) {
        (true, true, _) => "Your vault is here.",
        (true, false, _) => "A vault is here. This device joins it.",
        (false, true, _) => {
            "There is no vault in this folder. Check that Syncthing has finished, and that this is the right folder."
        },
        (false, false, true) => "This folder is empty.",
        (false, false, false) => {
            "This folder holds other files. Writer Aid adds its own folders and leaves the rest alone."
        },
    };
    let mut lines = vec![first];
    if !view.signs.syncthing {
        lines.push("Syncthing does not keep this folder in step yet. Add it in Syncthing too.");
    }
    About {
        lines,
        use_it: view.signs.vault || !joining,
    }
}

/// The signs shown beside a folder's name.
pub fn signs(signs: FolderSigns) -> impl Iterator<Item = &'static str> {
    [
        signs.syncthing.then_some("Synced by Syncthing"),
        signs.vault.then_some("Holds a vault"),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
mod tests {
    use wa_api::{FolderSigns, FolderStep, FolderView, StorageAccess};

    use super::{About, Step, about, signs, step};

    const VAULT: FolderSigns = FolderSigns {
        vault: true,
        syncthing: true,
    };
    const SYNCTHING: FolderSigns = FolderSigns {
        vault: false,
        syncthing: true,
    };
    const PLAIN: FolderSigns = FolderSigns {
        vault: false,
        syncthing: false,
    };

    /// A folder that may be used, holding other files.
    fn view(signs: FolderSigns) -> FolderView {
        FolderView {
            here: FolderStep {
                name: "Writer Aid".to_owned(),
                path: Some("/storage/demo/Writer Aid".to_owned()),
            },
            above: Vec::new(),
            usable: true,
            empty: false,
            signs,
            folders: Vec::new(),
        }
    }

    fn text(about: &About) -> String {
        about.lines.join(" ")
    }

    #[test]
    fn the_step_follows_access_and_the_return() {
        assert_eq!(step(None, true), Step::Asking);
        let off = Some(StorageAccess::Off);
        assert_eq!(step(off, false), Step::Ask(false));
        assert_eq!(step(off, true), Step::Ask(true));
        assert_eq!(step(Some(StorageAccess::TooOld), false), Step::TooOld);
        assert_eq!(step(Some(StorageAccess::On), true), Step::Browse);
    }

    #[test]
    fn a_joining_device_needs_a_vault_there() {
        let none = about(&view(SYNCTHING), true);
        assert!(!none.use_it, "nothing to join");
        assert!(text(&none).contains("no vault"), "{none:?}");
        let found = about(&view(VAULT), true);
        assert!(found.use_it);
        assert_eq!(text(&found), "Your vault is here.");
    }

    #[test]
    fn it_says_what_the_folder_holds() {
        let say = |folder: &FolderView| text(&about(folder, false));
        let empty = FolderView {
            empty: true,
            ..view(SYNCTHING)
        };
        assert!(say(&empty).contains("empty"));
        assert!(!say(&empty).contains("Add it"));
        assert!(say(&view(SYNCTHING)).contains("leaves the rest alone"));
        assert!(say(&view(VAULT)).contains("joins it"));
        assert!(say(&view(PLAIN)).contains("Add it in Syncthing"));
    }

    #[test]
    fn the_top_cannot_be_used() {
        let top = FolderView {
            usable: false,
            ..view(PLAIN)
        };
        let said = about(&top, false);
        assert!(!said.use_it);
        assert!(text(&said).contains("make a new one"), "{said:?}");
    }

    #[test]
    fn signs_are_shown_only_when_true() {
        assert_eq!(signs(VAULT).count(), 2);
        assert_eq!(signs(PLAIN).count(), 0);
    }
}
