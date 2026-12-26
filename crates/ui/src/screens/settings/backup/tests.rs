use leptos::prelude::{GetUntracked, RwSignal};
use wa_api::{BackupCheck, ImportReport};
use wa_domain::SkippedFile;

use super::words::{check_warning, export_words, summary, written_words};
use super::{Ask, submit};

#[test]
fn the_export_warning_names_only_the_pictures_left_out() {
    assert_eq!(
        check_warning(BackupCheck::default()),
        None,
        "nothing to warn of"
    );
    let pins_only = BackupCheck {
        maps_without_image: 0,
        pins: 2,
        images: 0,
    };
    assert_eq!(
        check_warning(pins_only),
        None,
        "pins alone need no question"
    );
    let both = BackupCheck {
        maps_without_image: 2,
        pins: 1,
        images: 0,
    };
    assert_eq!(
        check_warning(both).as_deref(),
        Some("2 map pictures are not in this backup. Keep your original image files."),
        "the question names the pictures and not the pins",
    );
}

#[test]
fn pins_alone_are_written_at_once_and_pictures_ask() {
    use super::gate::{Export, Write};
    let write = || Write {
        path: "/chosen".to_owned(),
        scope: wa_domain::ExportScope::Vault,
        pins: 2,
    };
    let pins_only = BackupCheck {
        maps_without_image: 0,
        pins: 2,
        images: 0,
    };
    assert_eq!(
        Export::default().checked(write(), check_warning(pins_only)),
        Some(write()),
        "written at once",
    );
    let pictures = BackupCheck {
        maps_without_image: 1,
        pins: 2,
        images: 0,
    };
    assert_eq!(
        Export::default().checked(write(), check_warning(pictures)),
        None,
        "asks first",
    );
}

#[test]
fn the_export_says_how_many_pins_it_holds_and_who_can_import_it() {
    assert_eq!(
        export_words(4, 0),
        "Exported 4 files, not encrypted.",
        "no pins, nothing more"
    );
    assert_eq!(
        export_words(4, 1),
        "Exported 4 files, not encrypted. 1 pin included. Versions before 0.7 cannot import this backup.",
    );
    assert_eq!(
        export_words(4, 2),
        "Exported 4 files, not encrypted. 2 pins included. Versions before 0.7 cannot import this backup.",
    );
}

#[test]
fn the_summary_says_how_many_pins_were_not_imported() {
    let mut report = ImportReport {
        pages: 1,
        ..ImportReport::default()
    };
    report.pins_left_out = 1;
    assert_eq!(
        summary(&report),
        "Imported 1 page and 0 snapshots. 1 pin was not imported.",
    );
    report.pins_left_out = 3;
    assert_eq!(
        summary(&report),
        "Imported 1 page and 0 snapshots. 3 pins were not imported.",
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

#[test]
fn the_summary_says_how_many_pins_came_and_why_others_did_not() {
    let mut report = ImportReport {
        pages: 2,
        pins: 12,
        ..ImportReport::default()
    };
    assert_eq!(
        summary(&report),
        "Imported 2 pages, 0 snapshots and 12 pins."
    );
    (report.pins, report.pins_left_out, report.pins_off) = (0, 12, true);
    assert_eq!(
        summary(&report),
        "Imported 2 pages and 0 snapshots. 12 pins were not imported: this version cannot add \
         pins yet, so keep the backup folder.",
    );
}

#[test]
fn a_blank_folder_sends_nothing_and_leaves_the_dialog_open() {
    let open = RwSignal::new(true);
    for path in ["", "   "] {
        let sent = submit(open, Some(Ask::Export(None)), path.to_owned());
        assert_eq!(sent, None, "{path:?}");
    }
    assert!(open.get_untracked());
}

#[test]
fn a_folder_closes_the_dialog_and_is_sent_once() {
    let open = RwSignal::new(true);
    let click = || submit(open, Some(Ask::Export(None)), "~/backup".to_owned());
    assert_eq!(click(), Some((Ask::Export(None), "~/backup".to_owned())));
    assert!(!open.get_untracked());
    assert_eq!(click(), None, "a second click sends nothing");
}

#[test]
fn a_closed_or_cancelled_dialog_sends_nothing() {
    let open = RwSignal::new(false);
    let sent = submit(open, Some(Ask::Import(None)), "~/backup".to_owned());
    assert_eq!(sent, None);
    assert_eq!(
        submit(RwSignal::new(true), None, "~/backup".to_owned()),
        None
    );
}

#[test]
fn only_the_demo_says_that_no_files_were_written() {
    let words = written_words(4, 0);
    if cfg!(feature = "demo") {
        assert_eq!(
            words,
            "Demo: no files were written. In the app: Exported 4 files, not encrypted."
        );
    } else {
        assert_eq!(words, export_words(4, 0), "the app's words are unchanged");
    }
}
