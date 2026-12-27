//! The words of the backup dialogs: what an export leaves out or holds, what an import did.

use wa_api::{BackupCheck, ImportReport};

use crate::backend::EXPORT_NOTE;

/// What an export says once written: the files, and the pins it holds, which versions before
/// 0.7 refuse.
pub fn export_words(files: u32, pins: u32) -> String {
    let written = format!("Exported {files} files, not encrypted.");
    match pins {
        0 => written,
        1 => format!("{written} 1 pin included. Versions before 0.7 cannot import this backup."),
        n => format!("{written} {n} pins included. Versions before 0.7 cannot import this backup."),
    }
}

/// What the writer reads after a write: [`export_words`], after the build's note. The app's
/// note is empty; the browser demo's says that no files were written.
pub fn written_words(files: u32, pins: u32) -> String {
    format!("{EXPORT_NOTE}{}", export_words(files, pins))
}

/// What the backup leaves out, said before the write; `None` when nothing is left out.
pub fn check_warning(check: BackupCheck) -> Option<String> {
    let pictures = match check.maps_without_image {
        0 => return None,
        1 => "1 map picture is not in this backup. Keep your original image file.".to_owned(),
        n => format!("{n} map pictures are not in this backup. Keep your original image files."),
    };
    Some(pictures)
}

/// "Imported 12 pages and 2 snapshots.", then what was left out, if anything was.
pub fn summary(report: &ImportReport) -> String {
    let mut text = added(report);
    match report.maps_without_image {
        0 => {},
        1 => text = format!("{text} 1 map has no picture."),
        n => text = format!("{text} {n} maps have no picture."),
    }
    if report.pins_left_out > 0 {
        text = format!(
            "{text} {}",
            pins_left(report.pins_left_out, report.pins_off)
        );
    }
    if let Ok(left) = u32::try_from(report.skipped.len())
        && left > 0
    {
        text = format!("{text} {} left out.", plural(left, "file"));
    }
    text
}

/// The sentence naming what was added; marks and pins only when there are any.
fn added(report: &ImportReport) -> String {
    let mut parts = vec![
        plural(report.pages, "page"),
        plural(report.snapshots, "snapshot"),
    ];
    if report.marks > 0 {
        parts.push(plural(report.marks, "mark"));
    }
    if report.pins > 0 {
        parts.push(plural(report.pins, "pin"));
    }
    let last = parts.pop().unwrap_or_default();
    format!("Imported {} and {last}.", parts.join(", "))
}

/// The pins left out, and why when this version cannot add any yet.
fn pins_left(count: u32, off: bool) -> String {
    let were = if count == 1 { "was" } else { "were" };
    let pins = plural(count, "pin");
    if off {
        format!(
            "{pins} {were} not imported: this version cannot add pins yet, so keep the backup folder."
        )
    } else {
        format!("{pins} {were} not imported.")
    }
}

/// "1 pin", "2 pins".
fn plural(count: u32, one: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {one}s")
    }
}
