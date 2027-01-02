//! The contract between the Writer Aid UI and its backend.
//!
//! Every feature is a [`Call`]: a serializable request struct with a stable
//! [`Call::NAME`] and a typed [`Call::Reply`]. The UI sends a [`Request`];
//! the backend answers `Result<serde_json::Value, ApiError>`.
//! Adding a feature = add a call here, handle it in `wa-workspace` (or `wa-app`
//! for vault/sync/settings), call it from `wa-ui`.

mod biometric;
mod board;
mod clipboard;
mod compare;
mod conflicts;
mod continuity;
mod cuts;
mod devices;
mod dictionary;
mod error;
mod export;
mod facts;
mod find;
mod folder;
mod graph;
mod history;
mod image;
mod import;
mod inbox;
mod ledger;
mod maps;
mod marks;
mod mentions;
mod organize;
mod pages;
mod phone_folder;
mod pins;
mod progress;
mod rekey;
mod relations;
mod replace;
pub mod saving;
mod scenes;
mod session;
mod settings;
mod share;
mod story;
mod sync;
mod table;
mod trash;
mod webdav;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

pub use biometric::{
    BiometricOutcome, Biometrics, DisableBiometrics, EnableBiometrics, GetBiometrics,
    UnlockBiometrics,
};
pub use board::{
    BoardCharacter, BoardFinding, BoardGroup, BoardRelation, BoardScene, GetStoryBoard, StoryBoard,
};
pub use clipboard::WriteClipboard;
pub use compare::{BringBack, BroughtBack, CompareSnapshot, SnapshotCompared, UndoBringBack};
pub use conflicts::{Conflict, ListConflicts};
pub use continuity::{Continuity, Finding, FindingKind, Severity, Why};
pub use cuts::{
    CutEntry, CutList, CutNews, CutPage, CutSpot, CutToNote, DeleteCut, EmptyCuts, ListCuts,
    PlaceCut,
};
pub use devices::{
    DeviceList, DeviceRow, ListDevices, LockAnswer, LockOthers, OldBuilds, OldDevice,
};
pub use dictionary::{AddWord, ClearDictionary, GetDictionary, RemoveWord};
pub use error::ApiError;
pub use export::{
    BackupCheck, CompileManuscript, ExportBackup, ExportCheck, ExportMarkdown, ExportToFolder,
    ExportedFiles, ManuscriptDocx, SaveManuscript,
};
pub use facts::{ChangeThen, FactThen, GetSheetAsOf, RelationThen, SheetAsOf, SheetThen};
pub use find::{LooseEndRow, LooseEnds, SearchText, SearchTitles, TextHit, TitleHit};
pub use folder::{OpenLink, PickFolder};
pub use graph::{GetGraph, Graph, GraphEdge, GraphKind, GraphNode};
pub use history::{FreezeDraft, ListSnapshots, RestoreSnapshot, SnapshotInfo, TakeSnapshot};
pub use image::{
    DiscardImage, DropImage, GetImage, ImageData, ImageId, ImagePick, ImportImage, ImportedImage,
    PickImage, PictureProgress, PictureRefusal,
};
pub use import::{ImportFiles, ImportFromFolder, ImportReport};
pub use inbox::{
    Capture, DiscardDamaged, FileCapture, FileMode, GetSealedInbox, ListInbox, SealCapture,
    SealedInbox,
};
pub use ledger::{Ledger, LedgerEnd, LedgerSetup, ListLedger};
pub use maps::{
    MapGet, MapList, MapPicture, MapRemoveImage, MapSetImage, MapSummary, MapView, PictureState,
};
pub use marks::{
    AddMark, DeleteMark, EditMark, ListMarks, MarkRow, MarkSpan, PageMarks, ReadPage, ReadPages,
    SetMarkDone,
};
pub use mentions::{
    Appearance, Appearances, Excerpt, HarvestNames, LinkMentions, Linked, NameCandidate,
    NameExample, Spot,
};
pub use organize::{
    AllTitles, MovePage, PagePeek, PeekPage, PurgePage, RestorePage, TitleEntry, TrashPage,
};
pub use pages::{
    Backlink, Binder, CreatePage, Crumb, EditableMeta, GetPage, KindGroup, PageSummary, PageView,
    RefreshPage, SaveBody, SaveMeta, Saved, TreeNode, Wiki,
};
pub use phone_folder::{
    AskStorageAccess, BrowseFolders, FolderEntry, FolderSigns, FolderStep, FolderView,
    GetStorageAccess, MakeFolder, StorageAccess,
};
pub use pins::{
    MapPins, PageGone, PinDraft, PinOnPage, PinRef, PinRefusal, PinRemove, PinSave, PinView,
};
pub use progress::{GetBridge, SetBridge, SetLastOpen, WeekStats, WordTotal};
pub use rekey::{
    CancelRekey, ChangePassphrase, ConfirmNewWords, ConfirmRemoveOldVault, GetNewWords, GetRekey,
    KeepOnlyMine, LeftOut, LostImage, LostKind, RekeyStatus, RekeyStep, RemoveOldRefusal,
    RemoveOldVault, ResumeRekey, StartRekey,
};
pub use relations::{
    AllRelations, ListRelations, RelationDraft, RelationGroup, RelationRow, RemoveRelation,
    SaveRelation,
};
pub use replace::{
    FindToReplace, ReplaceList, ReplacePage, ReplaceSpot, ReplaceTicked, ReplaceUndone,
    ReplaceWhat, Replaced, SkipReason, SkippedPage, SpotAt, SpotDoubt, SpotHint, SpotPlace,
    TickedPage, UndoReplace,
};
pub use scenes::{MergeScenes, SceneRefusal, SceneSplit, ScenesMerged, SplitScene, UndoScene};
pub use session::{
    CheckForget, CreateVault, CreatedVault, FORGET_WORD, ForgetCheck, ForgetVault, GetSession,
    LockVault, RecoverVault, SessionState, SessionStatus, UnlockVault,
};
pub use settings::table::{Column, TableSort, TableView};
pub use settings::{
    CutPrefs, EditorFont, EditorPrefs, GetKeyboard, GetSettings, Hat, Keyboard, KeyboardLearning,
    LayoutPrefs, LensLanguage, MarksInEditor, Markup, SetSettings, Settings, Spelling, Theme,
    Typography,
};
pub use share::{SharedReport, TakeShared};
pub use story::{
    AgeAt, CalendarView, GetCalendar, GetLens, GetTimeline, Lens, Neighbor, OtherCalendar,
    SetCalendar, Timeline, TimelineEntry, UseCalendar,
};
pub use sync::{
    ConnectFolder, DisconnectRemote, DropboxBegin, DropboxFinish, DropboxPending, DropboxStart,
    OpenDropboxConsole, RemoteKind, SyncNow, SyncPhase, SyncProblem, SyncStatus,
    UnreadableVersions, is_app_key,
};
pub use table::{KindTable, TableRow, WikiTable};
pub use trash::{
    Goes, ListTrash, ParentNow, ReadTrash, RestoreTrash, Restored, TrashEntry, TrashReading,
    TrashText, TrashedBelow, UndoRestore,
};
pub use webdav::{
    ConnectWebDav, MoveCheck, NextcloudBegin, NextcloudCancel, NextcloudFinish, NextcloudPending,
    NextcloudStart, PrepareMove,
};

/// A typed request from the UI to the backend.
pub trait Call: Serialize + DeserializeOwned {
    /// Stable wire name, such as `page.get`. Never reused for another call.
    const NAME: &'static str;
    /// What the backend answers.
    type Reply: Serialize + DeserializeOwned;
}

/// A call on the wire: its name and its arguments as JSON.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Request {
    /// [`Call::NAME`] of the call.
    pub name: String,
    /// The call struct, serialized.
    pub args: serde_json::Value,
}

impl Request {
    /// Packs a typed call.
    ///
    /// # Errors
    /// Returns [`ApiError::Invalid`] if the call cannot be serialized.
    pub fn new<C: Call>(call: &C) -> Result<Self, ApiError> {
        let args = serde_json::to_value(call).map_err(|err| ApiError::Invalid(err.to_string()))?;
        Ok(Self {
            name: C::NAME.to_owned(),
            args,
        })
    }
}

/// Decodes the arguments of a request into the call type `C`.
///
/// # Errors
/// Returns [`ApiError::Invalid`] if the arguments do not match `C`.
pub fn decode_args<C: Call>(request: &Request) -> Result<C, ApiError> {
    serde_json::from_value(request.args.clone()).map_err(|err| ApiError::Invalid(err.to_string()))
}

/// Encodes a reply for the wire.
///
/// # Errors
/// Returns [`ApiError::Invalid`] if the reply cannot be serialized.
pub fn encode_reply<C: Call>(reply: &C::Reply) -> Result<serde_json::Value, ApiError> {
    serde_json::to_value(reply).map_err(|err| ApiError::Invalid(err.to_string()))
}
