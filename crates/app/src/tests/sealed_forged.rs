//! Forged sealed captures (ADR 0030): whoever can write in the app's folder can add a
//! capture, and never replace a page with it.

use std::fs;

use wa_api::{DiscardDamaged, GetPage};
use wa_vault::{InboxKey, fsx};
use wa_workspace::demo_page_id;

use super::PASSPHRASE;
use super::join::{save, unlock};
use super::lineage::{PAGE, pair, settle};
use super::remote::Cloud;
use super::sealed::{inbox_dir, key_file, lock, waiting};

#[test]
fn a_forged_capture_never_replaces_a_synced_page_whose_file_was_deleted() {
    let cloud = Cloud::default();
    let (laptop, phone) = pair(&cloud);
    save(&laptop, PAGE, "The synthetic original.");
    settle(&[&laptop, &phone]);
    lock(&laptop);
    let id = demo_page_id(PAGE);
    fs::remove_file(laptop.vault_dir().join(format!("pages/{id}.wa"))).unwrap();
    let key = InboxKey::from_bytes(&fs::read(key_file(&laptop)).unwrap()).unwrap();
    let forged = br#"{"text":"FORGED","at":1,"extra":{}}"#;
    let file = inbox_dir(&laptop).join(format!("{id}.was"));
    fs::create_dir_all(inbox_dir(&laptop)).unwrap();
    fsx::write_atomic(&file, &key.seal(&id, forged).unwrap()).unwrap();
    unlock(&laptop, PASSPHRASE).unwrap();
    assert!(
        laptop.ask(&GetPage { id }).is_err(),
        "not filed as the page"
    );
    let state = waiting(&laptop);
    assert_eq!((state.waiting, state.unreadable), (0, 1), "kept, counted");
    assert_eq!(state.damaged, 0, "it opens, so it is not offered");
    laptop.ask(&DiscardDamaged).unwrap();
    assert!(file.is_file(), "never removed as damaged");
    let text = phone.ask(&GetPage { id }).unwrap().page.body;
    assert_eq!(text, "The synthetic original.");
}
