use wa_api::{BackupCheck, ImportReport};
use wa_domain::SkippedFile;

use super::{check_warning, summary};

#[test]
fn the_export_warning_names_the_pictures_left_out_or_stays_silent() {
    assert_eq!(
        check_warning(BackupCheck::default()),
        None,
        "nothing to warn of"
    );
    let two = BackupCheck {
        maps_without_image: 2,
        images: 0,
    };
    assert_eq!(
        check_warning(two).as_deref(),
        Some("2 map pictures are not in this backup."),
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

#[test]
fn the_summary_says_how_many_maps_lack_their_picture() {
    let mut report = ImportReport {
        pages: 1,
        ..ImportReport::default()
    };
    report.maps_without_image = 1;
    assert_eq!(
        summary(&report),
        "Imported 1 page and 0 snapshots. 1 map has no picture.",
    );
    report.maps_without_image = 3;
    assert_eq!(
        summary(&report),
        "Imported 1 page and 0 snapshots. 3 maps have no picture.",
    );
}
