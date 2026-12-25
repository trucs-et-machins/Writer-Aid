//! Importing a backup export back into the open vault, as new pages.

use serde::{Deserialize, Serialize};
use wa_domain::{PageId, SkippedFile};

use crate::Call;

/// What an import did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportReport {
    /// Pages added.
    pub pages: u32,
    /// Snapshots added.
    pub snapshots: u32,
    /// Reading marks added (0 from apps before 0.5).
    #[serde(default)]
    pub marks: u32,
    /// Pins added (0 when the backup has none or they are not imported in this build).
    #[serde(default)]
    pub pins: u32,
    /// Pins left out: their page or map was not imported, or there were too many on a map.
    #[serde(default)]
    pub pins_left_out: u32,
    /// Whether those pins were left out because this build cannot add pins yet.
    #[serde(default)]
    pub pins_off: bool,
    /// Imported maps whose picture is not on this device, so they show no picture.
    #[serde(default)]
    pub maps_without_image: u32,
    /// Files left out, by path inside the export, with fixed-word reasons.
    pub skipped: Vec<SkippedFile>,
    /// The first page added at the top of the import, to open.
    pub first: Option<PageId>,
}

/// Adds the pages of export files (relative `/` paths and contents) to the vault, with new
/// ids, under `parent` (manuscript pages) or at the top level. Never changes an existing page.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportFiles {
    /// The files.
    pub files: Vec<(String, String)>,
    /// Where the top pages go; `None` for the top level.
    pub parent: Option<PageId>,
    /// Whether pins are imported; the app passes false while pins are switched off.
    #[serde(default)]
    pub with_pins: bool,
}

impl Call for ImportFiles {
    const NAME: &'static str = "import.files";
    type Reply = ImportReport;
}

/// Reads an export folder (desktop) and imports it as [`ImportFiles`] does. An empty path
/// asks the writer to pick a folder.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportFromFolder {
    /// Absolute path of the export folder.
    pub path: String,
    /// Where the top pages go; `None` for the top level.
    #[serde(default)]
    pub parent: Option<PageId>,
    /// Import pins although a listed device is too old to show them.
    #[serde(default)]
    pub anyway: bool,
}

impl Call for ImportFromFolder {
    const NAME: &'static str = "import.from_folder";
    type Reply = ImportReport;
}
