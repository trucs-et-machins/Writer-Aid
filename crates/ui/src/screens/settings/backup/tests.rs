use wa_api::{BackupCheck, ImportReport};
use wa_domain::SkippedFile;

use super::{check_warning, summary};

#[test]
fn the_export_warning_names_pictures_and_pins_or_stays_silent() {
    let none = BackupCheck::default();
    assert_eq!(check_warning(&none), None, "nothing to warn of");
    let both = BackupCheck {
        maps_without_image: 2,
        pins: 1,
        images: 0,
    };
    assert_eq!(
        check_warning(&both).as_deref(),
        Some(
            "2 map pictures are not in this backup. 1 pin: versions before 0.7 cannot import this backup."
        ),
        "pictures first, then pins"
    );
}

#[test]
fn the_summary_counts() {
    let mut report = ImportReport {
        pages: 1,
        snapshots: 2,
        ..ImportReport::default()
    };
    assert_eq!(
        summary(&report),
        "Imported 1 page and 2 snapshots.",
        "plain"
    );
    report.skipped.push(SkippedFile {
        file: "a.md".into(),
        reason: "x".into(),
    });
    assert_eq!(
        summary(&report),
        "Imported 1 page and 2 snapshots. 1 file left out.",
        "left out"
    );
    report.marks = 3;
    report.skipped.clear();
    assert_eq!(
        summary(&report),
        "Imported 1 page, 2 snapshots and 3 marks.",
        "marks"
    );
}
