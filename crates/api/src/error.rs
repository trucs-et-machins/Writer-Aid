//! Why a call failed.

use serde::{Deserialize, Serialize};

use crate::{OldDevice, PictureRefusal, PinRefusal, RemoveOldRefusal, SceneRefusal};

/// Why a call failed. Messages never contain the writer's text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(tag = "error", content = "detail", rename_all = "snake_case")]
pub enum ApiError {
    /// The vault is locked; unlock first.
    #[error("the vault is locked")]
    Locked,
    /// No vault exists on this device yet.
    #[error("no vault on this device")]
    NoVault,
    /// The passphrase or recovery phrase is wrong.
    #[error("wrong passphrase or recovery phrase")]
    BadSecret,
    /// The page, snapshot or other item does not exist.
    #[error("not found")]
    NotFound,
    /// The request is malformed or breaks a rule.
    #[error("invalid request: {0}")]
    Invalid(String),
    /// No handler knows this call name.
    #[error("unknown call: {0}")]
    UnknownCall(String),
    /// Reading or writing the local vault failed.
    #[error("storage error: {0}")]
    Storage(String),
    /// Talking to the sync remote failed.
    #[error("sync error: {0}")]
    Sync(String),
    /// This build or platform cannot do that.
    #[error("not supported here: {0}")]
    Unsupported(String),
    /// `rekey.remove_old` refused; the reason says what to do.
    #[error("the old folder is kept: an image is not safe to remove")]
    RemoveOld(RemoveOldRefusal),
    /// A picture was refused; the reason is a fixed word, never the file name or content.
    #[error("the picture was refused")]
    Picture(PictureRefusal),
    /// No picture was picked under this token: it was used, dropped, locked away or replaced.
    #[error("the picked picture is no longer held")]
    TokenGone,
    /// A pin was refused; the reason is a fixed word.
    #[error("the pin was refused")]
    Pin(PinRefusal),
    /// A split, a merge or its undo was refused; the reason is a fixed word.
    #[error("the scenes were left as they are")]
    Scene(SceneRefusal),
    /// The item changed on another device since the version this request was built on.
    #[error("it changed on another device")]
    Conflict,
    /// The picture's bytes are not in this device yet; sync brings them.
    #[error("the picture is not here yet")]
    PictureNotHere,
    /// The picture was removed.
    #[error("the picture was removed")]
    PictureRemoved,
    /// The stored bytes do not match the picture's record.
    #[error("the picture is damaged")]
    PictureDamaged,
    /// The first picture or pin waits: these devices are older than this release. The writer
    /// may go on once with `anyway`.
    #[error("older devices must update first")]
    OldDevices {
        /// The devices that would refuse, by name and build.
        devices: Vec<OldDevice>,
    },
}
