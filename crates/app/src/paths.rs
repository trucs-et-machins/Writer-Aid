//! Where one installation keeps its files.

use std::path::{Path, PathBuf};
use std::{fs, io};

use wa_domain::{Id, VaultId};

pub(crate) use self::slot::{Slot, lost_note};
use wa_sync::{FORMAT_DIR, FORMAT3_DIR};
use wa_vault::{Format, ObjectKind, fsx};

/// Written in `v3/local/` once this device followed a re-key: from then on `v3/` is used.
/// Empty, the generation in use is in `v3/vault/`; holding a vault id, in `v3/<id>/vault/`.
const ACTIVE: &str = "active";

/// The folders and files under the app's data folder (`dev/` inside it for debug builds).
///
/// Everything of a vault format lives in its own folder, `v2/` or `v3/` once this device
/// followed a re-key (ADR 0014, 0020), so a build of another format never sees it:
/// `<slot>/vault/` is the encrypted working copy that sync mirrors; `<slot>/local/`
/// never leaves the device. This device's id, settings and remote stay in `v2/local/`;
/// the re-key journal and the `active` marker in `v3/local/`.
#[derive(Clone, Debug)]
pub(crate) struct Paths {
    root: PathBuf,
    app: PathBuf,
    forced: Option<Slot>,
}

impl Paths {
    /// The layout below `root`, which is the app's whole data folder (tests).
    #[cfg(test)]
    pub(crate) fn new(root: PathBuf) -> Self {
        Self::within(root.clone(), root)
    }

    /// The layout below `root`, a folder inside the app's data folder `app` (debug builds).
    pub(crate) const fn within(app: PathBuf, root: PathBuf) -> Self {
        Self {
            root,
            app,
            forced: None,
        }
    }

    /// The same layout, for the slot of `format` whichever is in use: `v2/` or `v3/`.
    pub(crate) fn of(&self, format: Format) -> Self {
        self.at(match format {
            Format::V2 => Slot::V2,
            Format::V3 => Slot::V3,
        })
    }

    /// The same layout, for `slot` whichever is in use.
    pub(crate) fn at(&self, slot: Slot) -> Self {
        Self {
            forced: Some(slot),
            ..self.clone()
        }
    }

    /// The slot in use: `v2/` until this device followed a re-key.
    pub(crate) fn slot(&self) -> Slot {
        if let Some(slot) = &self.forced {
            return slot.clone();
        }
        match fsx::read_optional(&self.active_marker()) {
            Ok(Some(text)) if text.is_empty() => Slot::V3,
            Ok(Some(text)) => std::str::from_utf8(&text)
                .ok()
                .and_then(|id| VaultId::parse(id.trim()).ok())
                .map_or(Slot::V3, Slot::Later),
            Ok(None) | Err(_) => Slot::V2,
        }
    }

    /// The format in use: 3 once this device followed a re-key.
    pub(crate) fn active(&self) -> Format {
        match self.slot() {
            Slot::V2 => Format::V2,
            Slot::V3 | Slot::Later(_) => Format::V3,
        }
    }

    /// The file whose presence makes format 3 the one in use, and names its slot.
    pub(crate) fn active_marker(&self) -> PathBuf {
        self.root.join(FORMAT3_DIR).join("local").join(ACTIVE)
    }

    /// Makes `slot`, a format 3 one, the slot in use: written last when moving there.
    pub(crate) fn activate(&self, slot: &Slot) -> io::Result<()> {
        let text = match slot {
            Slot::Later(id) => id.to_string(),
            Slot::V2 | Slot::V3 => String::new(),
        };
        fsx::write_atomic(&self.active_marker(), text.as_bytes())
    }

    /// The slots holding a generation the one in use was re-keyed from, newest first; none
    /// on format 2. A re-key noticed and not followed yet, or one that lost, is not listed.
    pub(crate) fn older(&self) -> Vec<Self> {
        slot::older(self)
    }

    /// The slot here holding the vault `id`, in use or older.
    pub(crate) fn holding(&self, id: VaultId) -> Option<Self> {
        slot::holding(self, id)
    }

    /// The later slot staging a re-key to follow, if any: one of the generation in use, or
    /// one that won over it from a generation both came from (ADR 0026).
    pub(crate) fn next(&self) -> Option<(Self, wa_vault::Header)> {
        slot::next(self)
    }

    /// The data folder itself.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// The app's whole data folder: `root`, or the folder holding it in debug builds.
    pub(crate) fn app(&self) -> &Path {
        &self.app
    }

    /// What stays with the device whichever format is in use: `v2/local/`.
    fn shared(&self) -> PathBuf {
        self.root.join(FORMAT_DIR).join("local")
    }

    /// Everything of the slot in use.
    pub(crate) fn format(&self) -> PathBuf {
        match self.slot() {
            Slot::V2 => self.root.join(FORMAT_DIR),
            Slot::V3 => self.root.join(FORMAT3_DIR),
            Slot::Later(id) => self.root.join(FORMAT3_DIR).join(id.to_string()),
        }
    }

    /// The encrypted working copy.
    pub(crate) fn vault(&self) -> PathBuf {
        self.format().join("vault")
    }

    /// Device-local files.
    pub(crate) fn local(&self) -> PathBuf {
        self.format().join("local")
    }

    /// This device's id and name.
    pub(crate) fn device(&self) -> PathBuf {
        self.shared().join("device.json")
    }

    /// This device's [`wa_api::Settings`].
    pub(crate) fn settings(&self) -> PathBuf {
        self.shared().join("settings.json")
    }

    /// The remote's kind, folder and Dropbox app key.
    pub(crate) fn remote(&self) -> PathBuf {
        self.shared().join("remote.json")
    }

    /// The sync base for the current remote.
    pub(crate) fn sync_state(&self) -> PathBuf {
        self.local().join("sync-state.json")
    }

    /// Present while every object in the vault folder came from joining (see `sync/join.rs`).
    pub(crate) fn join_marker(&self) -> PathBuf {
        self.local().join("joining")
    }

    /// The Dropbox refresh token, sealed with the vault key.
    pub(crate) fn dropbox_secret(&self) -> PathBuf {
        self.local().join("secrets").join("dropbox.bin")
    }

    /// The fingerprint unlock slot (ADR 0023); Android only, never synced.
    pub(crate) fn biometric(&self) -> PathBuf {
        self.local().join("biometric.json")
    }

    /// Encrypted versions that could not become conflict copies, or gave way during a join.
    pub(crate) fn kept(&self) -> PathBuf {
        self.local().join("conflicts")
    }

    /// Captures sealed while locked, waiting for an unlock (ADR 0030).
    pub(crate) fn inbox(&self) -> PathBuf {
        self.local().join("inbox")
    }

    /// The public key captures are sealed to, written at each unlock (ADR 0030).
    pub(crate) fn inbox_key(&self) -> PathBuf {
        self.local().join("inbox-key")
    }
}

mod slot;

/// A free name in `kept/` for a damaged image file of `kind` and `id`: `<folder>-<id>-damaged.wa`,
/// then `-damaged-<n>`. Creates `kept/`.
pub(crate) fn free_damaged_name(
    kept: &Path,
    kind: ObjectKind,
    id: &[u8; 16],
) -> io::Result<PathBuf> {
    let folder = kind.folder().unwrap_or_default();
    let object = Id::<()>::from_bytes(*id);
    fs::create_dir_all(kept)?;
    (0..u32::MAX)
        .map(|n| match n {
            0 => kept.join(format!("{folder}-{object}-damaged.wa")),
            n => kept.join(format!("{folder}-{object}-damaged-{n}.wa")),
        })
        .find(|path| !path.exists())
        .ok_or_else(|| io::Error::from(io::ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::Paths;

    /// The Android privacy shield and keyboard request read the settings from their own copy of
    /// their path (`SETTINGS` in `LocalSettings.kt`): both must name the same file.
    #[test]
    fn kotlin_reads_the_settings_file_rust_writes() {
        let file = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("gen/android/app/src/main/java/dev/writeraid/app/LocalSettings.kt");
        let source = std::fs::read_to_string(file).unwrap();
        let (_, list) = source
            .split_once("SETTINGS = listOf(")
            .expect("a SETTINGS list");
        let (list, _) = list.split_once(')').unwrap();
        let kotlin: Vec<&str> = list.split('"').skip(1).step_by(2).collect();
        let root = PathBuf::from("/data");
        let settings = Paths::new(root.clone()).settings();
        let rust: Vec<String> = settings
            .strip_prefix(&root)
            .unwrap()
            .iter()
            .map(|part| part.to_str().unwrap().to_owned())
            .collect();
        assert_eq!(kotlin, rust, "LocalSettings.kt and Paths::settings differ");
    }
}
