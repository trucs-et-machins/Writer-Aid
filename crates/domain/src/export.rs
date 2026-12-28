//! Plain-text export: Obsidian-compatible Markdown files, the backup, the compiled manuscript
//! and the standard manuscript `.docx`.
//!
//! Layout of [`export_markdown`] (format 1, ADR 0015):
//! - binder pages go under `Manuscript/` as `NN Title.md`, numbered by rank among
//!   siblings; a page with children becomes a folder `NN Title/` holding its own
//!   `NN Title.md` (a folder note) and its children;
//! - template pages go under `Templates/`, other pages under a folder named after
//!   their kind's template title (`Characters/`), or after the kind key;
//! - names drop `/ \ : * ? " < > | # ^ [ ]`, keep at most 80 characters and never
//!   repeat across the export, ignoring case (` (2)` is added), so a link
//!   `[[name]]` always finds one file;
//! - trashed pages, and pages under a trashed page, are left out.
//!
//! [`export_backup`] adds, for the pages its scope covers, each snapshot as
//! `<page folder>/<page name>.snapshots/NN label.md`, and the manifest [`MANIFEST_FILE`];
//! [`export_backup_marked`] also their reading marks, in [`MARKS_FILE`].

mod compile;
mod data;
pub(crate) mod docx;
mod facts;
mod front;
#[cfg(test)]
mod guard;
mod manifest;
mod marks;
mod paths;
mod pins;
#[cfg(test)]
mod pins_tests;
mod snapshots;
mod tree;
mod yaml;

use std::collections::{BTreeMap, BTreeSet};

pub use self::compile::compile_manuscript;
pub(crate) use self::data::{
    CALENDAR, FIELD_CHANGES, KEY as DATA_KEY, MAP, PageData, STORY_DATE, SnapshotData,
};
pub use self::docx::{ManuscriptFont, ManuscriptStyle, manuscript_docx, manuscript_file_name};
pub(crate) use self::front::clean as link_text;
pub use self::manifest::{EXPORT_FORMAT, ExportManifest, ExportScope, MANIFEST_FILE};
pub(crate) use self::manifest::{FACTS_FORMAT, FORMAT_KEY, PINS_FORMAT, PLAIN_FORMAT};
pub(crate) use self::marks::read as read_marks;
pub use self::marks::{BackupMark, MARKS_FILE};
pub(crate) use self::pins::read as read_pins;
pub use self::pins::{BackupPin, PINS_FILE, backup_has_pins, rebind_pins, select_pins};
pub(crate) use self::snapshots::OF_KEY as SNAPSHOT_OF_KEY;
use crate::calendar::calendar_in_use;
use crate::ids::{PageId, SnapshotId};
use crate::mark::Mark;
use crate::page::{Extra, Page};
use crate::pin::Pin;
use crate::snapshot::Snapshot;
use crate::time::Timestamp;

/// One exported file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExportFile {
    /// Relative path inside the export folder, using `/`.
    pub path: String,
    /// File contents.
    pub content: String,
}

/// What a backup covers and how it is labelled.
#[derive(Clone, Copy, Debug)]
pub struct BackupOptions<'a> {
    /// The pages it covers.
    pub scope: &'a ExportScope,
    /// Version of the app writing it.
    pub app_version: &'a str,
    /// When it is written.
    pub now: Timestamp,
}

/// Every live page as Markdown with YAML front matter, sorted by path.
///
/// Front matter holds title, kind, status, synopsis, tags, aliases and the sheet
/// fields in template order (link fields as `"[[name]]"`), then `id`, `parent`, `rank`,
/// `created`, `updated` and, when there is any, `writer-aid`: the exact sheet values,
/// template and unknown keys as one line of JSON. Id links become `[[name]]` or
/// `[[name|text]]`, where `name` is the target's file name and `text` its label
/// or title; links to pages left out become plain text. Title links and comments are kept
/// as written. `field-changes` lists the facts by story date for people. Values are JSON, which YAML reads the same way.
pub fn export_markdown(pages: &BTreeMap<PageId, Page>) -> Vec<ExportFile> {
    let none = BTreeMap::new();
    let (mut files, _exported) = build(pages, &none, &ExportScope::Vault);
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

/// The pages `options.scope` covers as [`export_markdown`] writes them, their snapshots and
/// the manifest, sorted by path. Importing it into an empty vault gives the same pages.
pub fn export_backup(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    options: BackupOptions<'_>,
) -> Vec<ExportFile> {
    export_backup_marked(pages, snapshots, &[], options)
}

/// [`export_backup`] with the `marks` (live ones, open or done) of the pages it covers.
pub fn export_backup_marked(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    marks: &[&Mark],
    options: BackupOptions<'_>,
) -> Vec<ExportFile> {
    export_backup_with(pages, snapshots, marks, &[], options)
}

/// [`export_backup_marked`] with the `pins` (live ones) too. Format 3 when a page or a snapshot
/// holds facts by story date, else 2 when there are pins.
pub fn export_backup_with(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    marks: &[&Mark],
    pins: &[&Pin],
    options: BackupOptions<'_>,
) -> Vec<ExportFile> {
    let (mut files, exported) = build(pages, snapshots, options.scope);
    let snapshot_files = files
        .iter()
        .filter(|file| file.content.contains(SNAPSHOT_MARK))
        .count();
    let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let mut manifest = ExportManifest {
        format: PLAIN_FORMAT,
        app_version: options.app_version.to_owned(),
        exported: options.now.to_iso().unwrap_or_default(),
        scope: options.scope.clone(),
        pages: count(files.len() - snapshot_files),
        snapshots: count(snapshot_files),
        marks: None,
        maps: None,
        images_left_out: None,
        pins: None,
        note: manifest::NOTE.to_owned(),
        extra: Extra::new(),
    };
    let counts = counts_of(pages, pins, &exported);
    manifest.maps = (counts.maps > 0).then_some(counts.maps);
    manifest.images_left_out = (counts.images_left_out > 0).then_some(counts.images_left_out);
    if let Some((file, marked)) = marks::render(marks.iter().copied(), &exported) {
        manifest.marks = Some(count(marked));
        files.push(file);
    }
    if let Some((file, placed)) = pins::render(pins.iter().copied(), &exported) {
        manifest.pins = Some(count(placed));
        manifest.format = PINS_FORMAT;
        files.push(file);
    }
    if facts::any(pages, snapshots, &exported) {
        manifest.format = FACTS_FORMAT;
    }
    let text = serde_json::to_string_pretty(&manifest).unwrap_or_default();
    files.push(ExportFile {
        path: MANIFEST_FILE.to_owned(),
        content: format!("{text}\n"),
    });
    files.sort_by(|left, right| left.path.cmp(&right.path));
    files
}

/// What a backup of `scope` would hold beyond its pages: maps, map pictures left out, pins.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BackupCounts {
    /// Map pages it covers.
    pub maps: u32,
    /// Map pages whose picture is not in the backup (pictures are never written yet).
    pub images_left_out: u32,
    /// Pins it would write.
    pub pins: u32,
}

/// The [`BackupCounts`] of the backup of `scope` over `pages` and the live `pins`.
pub fn backup_counts(
    pages: &BTreeMap<PageId, Page>,
    pins: &[&Pin],
    scope: &ExportScope,
) -> BackupCounts {
    let (_files, exported) = build(pages, &BTreeMap::new(), scope);
    counts_of(pages, pins, &exported)
}

/// The [`BackupCounts`] over the pages `exported` holds.
fn counts_of(
    pages: &BTreeMap<PageId, Page>,
    pins: &[&Pin],
    exported: &BTreeSet<PageId>,
) -> BackupCounts {
    let maps: Vec<&Page> = exported
        .iter()
        .filter_map(|id| pages.get(id))
        .filter(|page| page.meta.map.is_some() || page.meta.kind.as_str() == MAP_KIND)
        .collect();
    let pictured = maps
        .iter()
        .filter(|page| {
            page.meta
                .map
                .as_ref()
                .is_some_and(|map| map.image.is_some())
        })
        .count();
    let kept = pins
        .iter()
        .filter(|pin| exported.contains(&pin.map) && exported.contains(&pin.page));
    let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    BackupCounts {
        maps: to_u32(maps.len()),
        images_left_out: to_u32(pictured),
        pins: to_u32(kept.count()),
    }
}

/// The kind of a map page (ADR 0029).
const MAP_KIND: &str = "map";

/// The line that marks a snapshot file's front matter.
const SNAPSHOT_MARK: &str = "\nsnapshot-of: ";

/// Page files of `scope`, then snapshot files of those pages; and the pages written.
fn build(
    pages: &BTreeMap<PageId, Page>,
    snapshots: &BTreeMap<SnapshotId, Snapshot>,
    scope: &ExportScope,
) -> (Vec<ExportFile>, BTreeSet<PageId>) {
    let vault = tree::Vault::scoped(pages, scope);
    let places = paths::assign(&vault);
    let links = front::Links::new(pages, &places);
    let calendar = calendar_in_use(pages.values());
    let mut files: Vec<ExportFile> = places
        .iter()
        .filter_map(|(id, place)| {
            let page = pages.get(id)?;
            let content = front::render(page, vault.spec(page), &links, &calendar);
            Some(ExportFile {
                path: place.path(),
                content,
            })
        })
        .collect();
    files.extend(snapshots::render(snapshots, &places, &links));
    (files, places.keys().copied().collect())
}
