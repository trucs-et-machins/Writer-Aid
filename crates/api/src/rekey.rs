//! Changing the passphrase, and re-keying the vault
//! ([ADR 0020](../../../docs/adr/0020-passphrase-change-and-rekey.md)).

use serde::{Deserialize, Serialize};

use crate::Call;

/// Sets a new passphrase on a re-keyed (format 3) vault and retires every other one, on
/// every device once synced. Fingerprint unlock turns off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangePassphrase {
    /// The passphrase that opens the vault now.
    pub current: String,
    /// The new one.
    pub new: String,
}

impl Call for ChangePassphrase {
    const NAME: &'static str = "rekey.change_passphrase";
    type Reply = ();
}

/// Retires every passphrase of a re-keyed (format 3) vault but `current`, on every device once
/// synced (WB-38). The passphrase and the 24 words stay the same; fingerprint unlock turns off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KeepOnlyMine {
    /// The passphrase to keep, which must open the vault now.
    pub current: String,
}

impl Call for KeepOnlyMine {
    const NAME: &'static str = "rekey.keep_only_mine";
    type Reply = RekeyStatus;
}

/// Re-keys the vault under a new passphrase: a new key and new recovery words. Runs until
/// the new vault is in use, then answers; [`GetRekey`] meanwhile shows the progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartRekey {
    /// The passphrase that opens the vault now.
    pub current: String,
    /// The new one.
    pub new: String,
}

impl Call for StartRekey {
    const NAME: &'static str = "rekey.start";
    type Reply = RekeyStatus;
}

/// Takes up a re-key a crash or a lost connection interrupted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResumeRekey {
    /// The new passphrase it was started with.
    pub new: String,
}

impl Call for ResumeRekey {
    const NAME: &'static str = "rekey.resume";
    type Reply = RekeyStatus;
}

/// Drops an interrupted re-key before the new vault is in use; nothing changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelRekey;

impl Call for CancelRekey {
    const NAME: &'static str = "rekey.cancel";
    type Reply = RekeyStatus;
}

/// Where a re-key stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetRekey;

impl Call for GetRekey {
    const NAME: &'static str = "rekey.status";
    type Reply = RekeyStatus;
}

/// The new recovery words, while they wait to be confirmed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetNewWords;

impl Call for GetNewWords {
    const NAME: &'static str = "rekey.words";
    type Reply = Vec<String>;
}

/// Confirms the new words with some of them: `(position from 1, word)`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmNewWords {
    /// The words typed, each with its position.
    pub words: Vec<(u8, String)>,
}

impl Call for ConfirmNewWords {
    const NAME: &'static str = "rekey.confirm";
    type Reply = RekeyStatus;
}

/// Removes the folder of the old key, here and in the sync place. Refused while a device
/// in the list has not followed the re-key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoveOldVault;

impl Call for RemoveOldVault {
    const NAME: &'static str = "rekey.remove_old";
    type Reply = RekeyStatus;
}

/// Removes the old folder like [`RemoveOldVault`], after the writer confirms the images it
/// refused for as lost: `acknowledge` must be the exact list the refusal named.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfirmRemoveOldVault {
    /// The ids of the lost images, as the refusal listed them.
    pub acknowledge: Vec<String>,
}

impl Call for ConfirmRemoveOldVault {
    const NAME: &'static str = "rekey.remove_old_confirmed";
    type Reply = RekeyStatus;
}

/// Why `rekey.remove_old` refused, with what the writer can do about it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "reason", rename_all = "snake_case")]
pub enum RemoveOldRefusal {
    /// Images this device knows are not safe to remove yet: the new generation does not open
    /// them here, or the sync place does not hold them. Nothing confirms this; the next
    /// sync or start brings the images across. Refused without a way out.
    NotCopied {
        /// How many images are not copied.
        count: u32,
    },
    /// Pages, images, pins or other records lost everywhere or unreadable. Confirm with
    /// [`ConfirmRemoveOldVault`].
    LostImages {
        /// What is lost, by kind, id, size and (for an image with readable metadata) name.
        images: Vec<LostImage>,
    },
}

/// What a lost record is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LostKind {
    /// A picture.
    #[default]
    Picture,
    /// A map pin; it has no bytes or name.
    Pin,
    /// A page; its title cannot be read.
    Page,
    /// Anything else kept with the pages: an older version, a mark, a relationship or a
    /// device's own notes.
    Other,
}

/// Something that is lost everywhere or cannot be read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LostImage {
    /// Its id, as a file name without `.wa`.
    pub id: String,
    /// The size of its stored bytes, in bytes (0 if none are here).
    pub bytes: u64,
    /// Its name, only when the metadata can be read.
    pub name: Option<String>,
    /// Its newest version is lost, but an older one comes back once this is confirmed.
    #[serde(default)]
    pub older: bool,
    /// What it is.
    #[serde(default)]
    pub kind: LostKind,
}

/// How many records beside images a re-key left out, because their files are damaged or
/// missing here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    /// Pages.
    pub pages: u32,
    /// Map pins.
    pub pins: u32,
    /// Older versions, marks, relationships and devices' own notes.
    pub other: u32,
}

/// A re-key, as the UI shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RekeyStatus {
    /// The step it is at.
    pub step: RekeyStep,
    /// Files sent so far, of `total`.
    pub done: u32,
    /// Files to send.
    pub total: u32,
    /// Why it stopped, if it did: it can be resumed.
    pub problem: Option<String>,
    /// The vault is format 3: a passphrase change needs no re-key.
    pub rekeyed: bool,
    /// The folder of the old key is still here.
    pub old_folder: bool,
    /// Images the re-key left out because they are damaged or missing here (their ids are
    /// kept in the re-key's state). Absent in replies of older builds.
    #[serde(default)]
    pub skipped_images: u32,
    /// The other records it left out, for the same reasons.
    #[serde(default)]
    pub left_out: LeftOut,
    /// How many passphrases open the vault: more than one after a recovery that rebuilt the
    /// header, or changes on two devices at once.
    #[serde(default)]
    pub passphrases: u32,
}

/// The steps of a re-key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RekeyStep {
    /// None under way.
    #[default]
    Idle,
    /// The new vault is being written and sent.
    Copying,
    /// The sync place may name the new vault already: the re-key can be resumed, never
    /// cancelled.
    Finishing,
    /// Done; the new words wait to be confirmed.
    Words,
}
