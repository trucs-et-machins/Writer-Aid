//! Plain-text export (the escape hatch: your words are never locked in) and the
//! standard manuscript `.docx`.

use serde::{Deserialize, Serialize};
use wa_domain::{ExportScope, ManuscriptStyle, PageId};

use crate::Call;

/// Files produced by an export.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportedFiles {
    /// Relative paths and contents.
    pub files: Vec<(String, String)>,
    /// Map pictures that are not in these files (pictures are never written yet).
    #[serde(default)]
    pub maps_without_images: u32,
}

/// What a backup of `scope` would hold beyond its pages, answered before anything is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupCheck {
    /// Map pictures that the backup leaves out.
    pub maps_without_image: u32,
    /// Pins the backup would write.
    pub pins: u32,
    /// Pictures the backup would write (0 until pictures are written).
    pub images: u32,
}

/// Asks what a backup of `scope` holds that needs the writer's attention; writes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportCheck {
    /// What would be exported; the whole vault when left out.
    #[serde(default)]
    pub scope: ExportScope,
}

impl Call for ExportCheck {
    const NAME: &'static str = "export.check";
    type Reply = BackupCheck;
}

/// Builds the Obsidian-compatible Markdown export of every live page in memory (no
/// snapshots, no manifest).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportMarkdown;

impl Call for ExportMarkdown {
    const NAME: &'static str = "export.markdown";
    type Reply = ExportedFiles;
}

/// Builds the backup export of `scope` in memory: pages, their snapshots and the manifest.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportBackup {
    /// What to export.
    pub scope: ExportScope,
}

impl Call for ExportBackup {
    const NAME: &'static str = "export.backup";
    type Reply = ExportedFiles;
}

/// Writes the backup export of `scope` into a folder (desktop); answers the file count.
/// Plaintext: the UI warns first. An empty path asks the writer to pick a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportToFolder {
    /// Absolute path of an empty or new folder, or of an earlier export.
    pub path: String,
    /// What to export; the whole vault when left out.
    #[serde(default)]
    pub scope: ExportScope,
}

impl Call for ExportToFolder {
    const NAME: &'static str = "export.to_folder";
    type Reply = u32;
}

/// Compiles the manuscript under `root` into one Markdown document.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompileManuscript {
    /// The book (or part) to compile.
    pub root: PageId,
}

impl Call for CompileManuscript {
    const NAME: &'static str = "export.compile";
    type Reply = String;
}

/// Builds the standard manuscript `.docx` of the book, part or chapter `root`, in memory.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ManuscriptDocx {
    /// The book, part or chapter to export.
    pub root: PageId,
    /// The writer's details and choices.
    pub style: ManuscriptStyle,
}

impl Call for ManuscriptDocx {
    const NAME: &'static str = "export.docx";
    type Reply = Vec<u8>;
}

/// Saves the standard manuscript `.docx` of `root` as a file (desktop).
/// Not encrypted: the dialog says so first. An empty path asks the writer where to save it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SaveManuscript {
    /// The book, part or chapter to export.
    pub root: PageId,
    /// The writer's details and choices.
    pub style: ManuscriptStyle,
    /// Absolute path of the `.docx` file to write; empty to ask.
    pub path: String,
    /// The file name the save dialog suggests.
    pub name: String,
}

impl Call for SaveManuscript {
    const NAME: &'static str = "export.save_docx";
    type Reply = ();
}
