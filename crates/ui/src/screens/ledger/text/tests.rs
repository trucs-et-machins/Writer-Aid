use wa_api::{Ledger, LedgerEnd, LedgerSetup};
use wa_domain::{MarkId, PageId};

use super::{counts, end_href, where_it_is};

fn end(chapter: Option<u32>, title: &str, at: Option<u32>) -> LedgerEnd {
    LedgerEnd {
        mark: MarkId::from_bytes([1; 16]),
        page: PageId::from_bytes([2; 16]),
        page_title: title.to_owned(),
        chapter,
        chapter_title: "Cataloguing".to_owned(),
        quote: "the glass".to_owned(),
        note: "No witness".to_owned(),
        at,
        conflict: false,
    }
}

#[test]
fn counts_name_only_what_there_is() {
    assert_eq!(counts(&Ledger::default()), None);
    let row = LedgerSetup {
        setup: end(Some(2), "The Five Rules", Some(4)),
        payoffs: Vec::new(),
    };
    let ledger = Ledger {
        open: vec![row.clone(), row],
        ..Ledger::default()
    };
    assert_eq!(counts(&ledger).as_deref(), Some("2 open"));
}

#[test]
fn an_end_reads_as_its_chapter_number_and_page() {
    let scene = end(Some(2), "The Five Rules", Some(4));
    assert_eq!(
        where_it_is(&scene),
        ("Ch. 2 · The Five Rules".to_owned(), None)
    );
    assert!(end_href(&scene).ends_with("?at=4"), "{}", end_href(&scene));
    let chapter = end(Some(2), "Cataloguing", Some(4));
    assert_eq!(where_it_is(&chapter).0, "Ch. 2");
    let lost = end(None, "Notes", None);
    assert_eq!(
        where_it_is(&lost),
        ("Notes".to_owned(), Some("Text changed: passage not found"))
    );
}
