//! The browser sign-in against answers in Nextcloud's own form (35.0.4).

use std::collections::{BTreeMap, VecDeque};

use super::{SignInPage, withdraw};
use crate::webdav::{Account, Address};
use crate::{Http, HttpRequest, HttpResponse, SyncError};

/// Answers in order, and remembers what was asked.
#[derive(Default)]
struct Script {
    replies: VecDeque<(u16, String)>,
    asked: Vec<(String, String)>,
    headers: Vec<String>,
}

impl Http for Script {
    fn post(&mut self, _: &str, _: &[(&str, &str)], _: &[u8]) -> Result<HttpResponse, SyncError> {
        Err(SyncError::Protocol("not asked with POST alone".to_owned()))
    }

    fn request(&mut self, request: &HttpRequest<'_>) -> Result<HttpResponse, SyncError> {
        let body = String::from_utf8_lossy(request.body).into_owned();
        self.asked
            .push((format!("{} {}", request.method, request.url), body));
        self.headers.push(format!("{:?}", request.headers));
        let (status, reply) = self.replies.pop_front().unwrap_or_default();
        Ok(HttpResponse {
            status,
            headers: BTreeMap::new(),
            body: reply.into_bytes(),
        })
    }
}

fn begun(origin: &str) -> String {
    format!(
        r#"{{"poll":{{"token":"canary+token","endpoint":"{origin}/nc/login/v2/poll"}},"login":"{origin}/nc/login/v2/flow/abc"}}"#
    )
}

fn server() -> Address {
    Address::nextcloud("cloud.example/nc").unwrap()
}

#[test]
fn an_account_arrives_once_access_is_granted() {
    let granted =
        r#"{"server":"http://evil.example","loginName":"ana@x.org","appPassword":"canary-pw"}"#;
    let mut http = Script::default();
    // Behind a proxy a server can call itself http, or by another name.
    let replies = [
        (200, begun("http://inside:8080")),
        (404, "[]".to_owned()),
        (200, granted.to_owned()),
    ];
    http.replies.extend(replies);
    let page = SignInPage::begin(&mut http, server()).unwrap();
    assert_eq!(
        page.login_url(),
        "https://cloud.example/nc/login/v2/flow/abc"
    );
    assert!(page.poll(&mut http).unwrap().is_none(), "still waiting");
    let account = page.poll(&mut http).unwrap().unwrap();
    assert_eq!(
        (account.user(), account.password()),
        ("ana@x.org", "canary-pw")
    );
    assert_eq!(
        account.address().as_text(),
        "https://cloud.example/nc/remote.php/webdav"
    );
    let polled = (
        "POST https://cloud.example/nc/login/v2/poll".to_owned(),
        "token=canary%2Btoken".to_owned(),
    );
    assert_eq!(http.asked[1..], [polled.clone(), polled]);
    assert_eq!(
        http.asked[0].0,
        "POST https://cloud.example/nc/index.php/login/v2"
    );
    assert!(
        http.headers[0].contains("Writer Aid"),
        "names the app password"
    );
    assert!(!format!("{page:?} {account:?}").contains("canary"));
}

#[test]
fn anything_else_is_no_nextcloud() {
    let elsewhere = begun("https://cloud.example").replace("/nc/login/v2/flow", "/login/v2/flow");
    let odd = begun("https://cloud.example").replace("flow/abc", "flow/abc?next=//evil");
    let script = begun("javascript:alert(1)//");
    for (status, body) in [
        (200, "<html>".to_owned()),
        (302, String::new()),
        (404, begun("https://x")),
        (200, elsewhere),
        (200, odd),
        (200, script.replace("//", "")),
    ] {
        let mut http = Script::default();
        http.replies.push_back((status, body.clone()));
        let page = SignInPage::begin(&mut http, server());
        assert!(
            matches!(page, Err(SyncError::Address(_))),
            "{status} {body}"
        );
    }
}

#[test]
fn trouble_while_waiting_is_not_a_refusal() {
    let mut http = Script::default();
    http.replies.extend([
        (200, begun("https://cloud.example")),
        (503, String::new()),
        (200, "{}".to_owned()),
    ]);
    let page = SignInPage::begin(&mut http, server()).unwrap();
    assert!(matches!(page.poll(&mut http), Err(SyncError::Offline(_))));
    assert!(matches!(page.poll(&mut http), Err(SyncError::Protocol(_))));
}

#[test]
fn an_app_password_is_withdrawn_at_the_server_it_is_for() {
    let mut http = Script::default();
    http.replies
        .extend([(200, String::new()), (401, String::new())]);
    let account = Account::new(server().nextcloud_files(), "ana", "pw").unwrap();
    withdraw(&mut http, &account).unwrap();
    assert_eq!(
        http.asked[0].0,
        "DELETE https://cloud.example/nc/ocs/v2.php/core/apppassword"
    );
    assert!(withdraw(&mut http, &account).is_err(), "said if it failed");
    let koofr = Account::new(Address::koofr().unwrap(), "ana", "pw").unwrap();
    assert!(withdraw(&mut http, &koofr).is_err(), "asks nobody else");
    assert_eq!(http.asked.len(), 2);
}
