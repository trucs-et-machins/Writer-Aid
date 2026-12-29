use wa_api::{ForgetCheck, RemoteKind};

use super::{cuts_line, explain, is_latest, same_count};

fn found(remote: RemoteKind, unsynced: u32) -> ForgetCheck {
    ForgetCheck {
        remote,
        unsynced,
        cuts: 0,
    }
}

#[test]
fn only_the_newest_check_is_used() {
    assert!(is_latest(3, 3));
    assert!(!is_latest(4, 3), "a newer check started");
}

#[test]
fn a_moved_count_is_not_the_one_shown() {
    let shown = found(RemoteKind::Folder, 0);
    assert!(same_count(&shown, &shown.clone()));
    assert!(!same_count(&shown, &found(RemoteKind::Folder, 2)));
    let cut = ForgetCheck { cuts: 1, ..shown };
    assert!(!same_count(&shown, &cut), "a cut more");
}

#[test]
fn the_dialog_warns_before_anything_is_lost() {
    let check = |remote, unsynced| explain(&found(remote, unsynced), false);
    let (calm, safe) = check(RemoteKind::Dropbox, 0);
    assert!(calm.is_none(), "all synced");
    assert!(safe.contains("stays safe in Dropbox"), "{safe}");
    let unsynced = check(RemoteKind::Folder, 2).0.unwrap();
    assert!(
        unsynced.starts_with("2 changes have not reached"),
        "{unsynced}"
    );
    for (remote, name) in [
        (RemoteKind::Nextcloud, "Nextcloud"),
        (RemoteKind::Koofr, "Koofr"),
        (RemoteKind::WebDav, "your WebDAV service"),
    ] {
        let kept = check(remote, 0).1;
        assert!(kept.contains(&format!("stays safe in {name}.")), "{kept}");
    }
    let only = check(RemoteKind::None, 9).0.unwrap();
    assert!(only.contains("only copy"), "no sync place");
}

#[test]
fn while_locked_it_says_what_could_be_counted() {
    let check = |unsynced| explain(&found(RemoteKind::Dropbox, unsynced), true);
    let (calm, safe) = check(0);
    assert!(calm.is_none(), "all synced");
    assert!(
        safe.contains("only its encrypted files can be counted"),
        "{safe}"
    );
    let one = check(1).0.unwrap();
    assert!(
        one.starts_with("1 file on this device has not reached Dropbox"),
        "{one}"
    );
    assert!(one.contains("Unlock and sync first"), "{one}");
}

#[test]
fn cuts_that_go_too_are_named() {
    assert_eq!(cuts_line(0), None);
    assert!(cuts_line(1).unwrap().starts_with("1 long cut kept"));
    assert!(cuts_line(3).unwrap().starts_with("3 long cuts kept"));
}
