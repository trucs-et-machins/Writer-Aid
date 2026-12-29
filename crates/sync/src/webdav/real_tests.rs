//! Against a real server on this machine, by hand: `docs/architecture/webdav.md` says how.

use std::sync::Mutex;

use super::client::Carry;
use super::nextcloud::{SignInPage, withdraw};
use super::{Account, Address, WebDavRemote, Writing};
use crate::testkit::{Replica, contract, page, text};
use crate::{Expect, Remote as _, SyncError, UreqHttp, Versioned};

/// Races tried: a small Nextcloud needs seconds for each.
const ROUNDS: usize = 6;

/// The server in `WA_WEBDAV` (`host path user password`, separated by spaces), if any.
fn account() -> Option<Account> {
    let given = std::env::var("WA_WEBDAV").ok()?;
    let parts: Vec<&str> = given.split(' ').collect();
    let [host, path, user, password] = *parts else {
        panic!("WA_WEBDAV is: host path user password");
    };
    let local = host.starts_with("127.0.0.1") || host.starts_with("localhost");
    assert!(local, "only a server on this machine");
    Some(Account::new(Address::plain(host, path), user, password).unwrap())
}

fn remote(account: &Account, writing: Writing, device: &str) -> WebDavRemote<UreqHttp> {
    let http = UreqHttp::with_https_only(false);
    WebDavRemote::new(http, account.copy(), writing, device)
}

/// Whether the engine tries again after `err`, in the same round or the next.
fn may_wait(err: &SyncError) -> bool {
    let refused = matches!(
        err,
        SyncError::Unreadable {
            path: _path,
            reason: _reason
        }
    );
    refused || matches!(err, SyncError::Conflict(_) | SyncError::Offline(_))
}

/// Removes everything this app has at the server.
fn wipe(account: &Account) {
    let mut at = remote(account, Writing::Aside, "wipe");
    let gone = at.client.send("DELETE", "", &Carry::default()).unwrap();
    assert!([204, 404].contains(&gone.status), "{}", gone.status);
}

#[test]
#[ignore = "needs a server in WA_WEBDAV"]
fn a_real_server_keeps_the_contract_and_two_devices_meet() {
    let Some(account) = account() else {
        return;
    };
    wipe(&account);
    let writing = super::check::tested(&mut remote(&account, Writing::Aside, "a")).unwrap();
    eprintln!("files are written {writing:?}");
    let direct = {
        let mut at = remote(&account, Writing::Direct, "a");
        super::write::make_folder(&mut at, "tmp").unwrap();
        super::check::trial(&mut at, "tmp/direct").unwrap()
    };
    eprintln!("a cut upload leaves the old file: {direct}");
    contract(&mut Versioned::new(remote(&account, writing, "a")));
    wipe(&account);
    super::check::tested(&mut remote(&account, writing, "a")).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let (mut a, mut b) = (
        Replica::new(dir.path(), "a"),
        Replica::joining(dir.path(), "b"),
    );
    let at = |device| Versioned::new(remote(&account, writing, device));
    let (mut at_a, mut at_b) = (at("a"), at("b"));
    a.edit(&page(1), "one");
    a.edit("blobs/00000000000000000000000001.wa", "picture");
    a.settle(&mut at_a);
    b.settle(&mut at_b);
    a.edit(&page(1), "from a");
    b.edit(&page(1), "from b");
    for _ in 0..3 {
        a.settle(&mut at_a);
        b.settle(&mut at_b);
    }
    let files = b.files();
    let texts: Vec<_> = files.values().map(|bytes| text(bytes)).collect();
    for owed in ["from a", "from b"] {
        assert!(texts.iter().any(|it| it == owed), "{owed} in {texts:?}");
    }
    assert!(
        at_a.list()
            .unwrap()
            .iter()
            .all(|entry| !entry.path.starts_with("tmp/"))
    );
    wipe(&account);
}

#[test]
#[ignore = "needs a server in WA_WEBDAV"]
fn whoever_was_told_saved_wrote_what_is_there() {
    let Some(account) = account() else {
        return;
    };
    wipe(&account);
    let writing = super::check::tested(&mut remote(&account, Writing::Aside, "a")).unwrap();
    let mut first = remote(&account, writing, "a");
    let (mut won, mut crossed) = (0, 0);
    for round in 0..ROUNDS {
        let path = format!("v2/{}", page(round));
        let rev = first.put(&path, b"old", &Expect::Absent).unwrap();
        let told = Mutex::new(Vec::new());
        std::thread::scope(|scope| {
            for n in 0..4 {
                let (path, rev, told) = (&path, &rev, &told);
                let mut at = remote(&account, writing, "r");
                scope.spawn(move || {
                    let bytes = format!("writer {n}").into_bytes();
                    match at.put(path, &bytes, &Expect::Rev(rev.clone())) {
                        Ok(own) => told.lock().unwrap().push((n, own)),
                        Err(err) => assert!(may_wait(&err), "{err:?}"),
                    }
                });
            }
        });
        let saved = told.into_inner().unwrap();
        let (bytes, now) = first.get(&path).unwrap();
        won += saved.len();
        crossed += saved.len().saturating_sub(1);
        for (n, own_rev) in saved {
            let own = bytes == format!("writer {n}").into_bytes();
            assert!(
                own || own_rev != now,
                "writer {n} believes in another's version"
            );
        }
    }
    eprintln!("told saved: {won} in {ROUNDS} rounds, of them replaced at once: {crossed}");
    wipe(&account);
}

#[test]
#[ignore = "needs a Nextcloud in WA_WEBDAV and a browser that grants access"]
fn a_browser_sign_in_gives_an_account_that_can_be_withdrawn() {
    let Some(known) = account() else {
        return;
    };
    let files = known.address().as_text();
    let host = files.trim_start_matches("http://").split('/').next();
    let mut http = UreqHttp::with_https_only(false);
    let page = SignInPage::begin(&mut http, Address::plain(host.unwrap(), "")).unwrap();
    eprintln!("LOGIN {}", page.login_url());
    let mut told = None;
    for _ in 0..40 {
        told = page.poll(&mut http).unwrap();
        if told.is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let own = told.unwrap();
    assert_ne!(own.password(), known.password(), "a password of its own");
    let works = |account: &Account| remote(account, Writing::Aside, "a").client.children("");
    assert!(works(&own).is_ok(), "signs in");
    assert!(page.poll(&mut http).unwrap().is_none(), "told once");
    withdraw(&mut http, &own).unwrap();
    assert!(matches!(works(&own), Err(SyncError::Auth)), "withdrawn");
}
