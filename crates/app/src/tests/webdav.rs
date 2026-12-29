//! WebDAV places through whole apps, against the fake server of `wa-sync`. Nothing here
//! reaches a network.

mod browser;
#[path = "../../../sync/src/webdav/fake.rs"]
mod fake;
mod moving;
mod review;
mod review_password;
mod sign_in;

use wa_api::{ApiError, ConnectWebDav, RemoteKind, SyncPhase, SyncStatus};
use wa_sync::{Http, HttpRequest, HttpResponse, SyncError};

use self::fake::{ADDRESS, Fake, PASSWORD, USER};
use super::Device;
use crate::error::AppError;
use crate::sync::{SignIn, connect_with};

/// Connects `device` to `fake` with `password`.
fn connect_as(device: &Device, fake: &Fake, password: &str) -> Result<SyncStatus, AppError> {
    let call = ConnectWebDav {
        service: RemoteKind::WebDav,
        address: ADDRESS.to_owned(),
        user: USER.to_owned(),
        password: password.to_owned(),
    };
    connect_with(&device.manager, call, || fake.clone())
}

/// Connects `device` to `fake`; the first round must succeed.
fn connect(device: &Device, fake: &Fake) {
    let status = connect_as(device, fake, PASSWORD).unwrap();
    assert_eq!(status.phase, SyncPhase::Idle, "{status:?}");
    assert_eq!(status.remote, RemoteKind::WebDav);
}

/// After an unlock: opens the place with the sealed sign-in, over the fake.
fn reopen(device: &Device, fake: &Fake) {
    let mut inner = device.manager.lock();
    let Some(SignIn::WebDav(sign_in)) = &inner.token else {
        panic!("no sign-in");
    };
    let remote = sign_in.remote(fake.clone());
    inner.live = Some(Box::new(remote));
}

/// What the writer reads about `err`.
fn words(err: AppError) -> String {
    ApiError::from(err).to_string()
}
