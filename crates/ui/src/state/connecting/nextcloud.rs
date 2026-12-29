//! Signing in to Nextcloud through the browser: begin, ask every few seconds, open again,
//! cancel. The app keeps the sign-in itself, also through a lock.

use leptos::prelude::{GetUntracked, GetValue, Set, SetValue, document};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, NextcloudBegin, NextcloudCancel, NextcloudFinish, NextcloudPending, OpenLink,
    RemoteKind,
};
use wa_domain::Timestamp;
use web_sys::VisibilityState;

use super::super::AppState;
use super::super::attempt::reason;
use super::{ADDRESS, Connecting, focus_field, set_new};
use crate::clock;

/// How long Nextcloud waits for "Grant access".
const WAIT_MS: i64 = 20 * 60 * 1000;
/// Shown once that time is over.
const TOO_LATE: &str = "Nextcloud waited 20 minutes. Open it again to start over.";

/// How long the sign-in still waits; nothing when that is not known.
pub fn time_left(until: Option<Timestamp>, now: Timestamp) -> Option<String> {
    let left = until?.millis().saturating_sub(now.millis());
    let minutes = left.saturating_add(59_999) / 60_000;
    Some(match minutes {
        ..=0 => "The time is up".to_owned(),
        1 => "1 minute left".to_owned(),
        _ => format!("{minutes} minutes left"),
    })
}

/// Starts signing in to the typed address; the app opens the page in the browser.
pub fn begin(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    let address = connecting.address.get_untracked().trim().to_owned();
    if address.is_empty() {
        focus_field(ADDRESS);
        return;
    }
    connecting.refused.set(false);
    connecting.unopened.set(false);
    connecting
        .attempt
        .run(app, &NextcloudBegin { address }, move |start| match start {
            Ok(start) => {
                start_clock(&connecting);
                show_page(&connecting, Some(start.login_url));
            },
            Err(ApiError::Unsupported(_)) => {
                start_clock(&connecting);
                connecting.unopened.set(true);
                resume(&connecting, app);
            },
            Err(error) => connecting.refuse(&error, ADDRESS),
        });
}

/// Asks the app for the sign-in that waits, and shows it or the address.
/// Call it once when a form appears.
pub fn resume(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    let asked = app.call(&NextcloudPending);
    spawn_local(async move {
        if let Ok(pending) = asked.await
            && !connecting.attempt.busy.get_untracked()
        {
            show_page(&connecting, pending.map(|start| start.login_url));
        }
    });
}

/// Asks once whether access was granted: only while the app is on screen, a sign-in
/// waits and no other question is under way.
pub fn ask(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    let visible = document().visibility_state() == VisibilityState::Visible;
    let page = connecting.page.get_untracked();
    if !visible
        || page.is_none()
        || connecting.asking.get_value()
        || connecting.attempt.busy.get_untracked()
    {
        return;
    }
    connecting.asking.set_value(true);
    let asked = app.call(&NextcloudFinish);
    spawn_local(async move {
        let reply = asked.await;
        connecting.asking.set_value(false);
        let current = connecting.page.get_untracked() == page;
        match reply {
            Ok(Some(status)) => connecting.finished(app, status),
            Ok(None) if current => keep_waiting(&connecting, app),
            Err(error) if current && error != ApiError::Locked => {
                set_new(connecting.attempt.error, Some(reason(&error)));
                resume(&connecting, app);
            },
            Ok(None) | Err(_) => {},
        }
    });
}

/// Nothing granted yet: waits on, or gives up once the time is over.
fn keep_waiting(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    let now = clock::now();
    let over = connecting
        .until
        .get_untracked()
        .is_some_and(|until| until < now);
    if over && !connecting.attempt.busy.get_untracked() {
        connecting
            .attempt
            .run(app, &NextcloudCancel, move |_reply| {
                show_page(&connecting, None);
                connecting.attempt.error.set(Some(TOO_LATE.to_owned()));
            });
    } else {
        set_new(connecting.attempt.error, None);
    }
}

/// Opens the same page again; the sign-in under way goes on.
pub fn open_again(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    let Some(url) = connecting.page.get_untracked() else {
        return;
    };
    let asked = app.call(&OpenLink { url });
    spawn_local(async move {
        if asked.await.is_err() {
            connecting.unopened.set(true);
        }
    });
}

/// Drops the sign-in and shows the address again.
pub fn cancel(connecting: &Connecting, app: AppState) {
    let connecting = *connecting;
    connecting.attempt.run(app, &NextcloudCancel, move |reply| {
        if reply.is_ok() {
            show_page(&connecting, None);
            focus_field(ADDRESS);
        }
    });
}

/// Notes when the sign-in that begins now ends.
pub fn start_clock(connecting: &Connecting) {
    let connecting = *connecting;
    let end = clock::now().millis().saturating_add(WAIT_MS);
    connecting.until.set(Some(Timestamp::from_millis(end)));
}

/// Shows the waiting step of `page`, or none.
pub fn show_page(connecting: &Connecting, page: Option<String>) {
    let connecting = *connecting;
    if page.is_none() {
        connecting.until.set(None);
        connecting.unopened.set(false);
    } else {
        connecting.by_password.set(false);
        connecting.choice.set(Some(RemoteKind::Nextcloud));
    }
    set_new(connecting.page, page);
}

#[cfg(test)]
mod tests {
    use wa_domain::Timestamp;

    use super::time_left;

    #[test]
    fn the_time_left_is_rounded_up_to_minutes() {
        let at = Timestamp::from_millis;
        let left = |ms: i64| time_left(Some(at(1_000_000 + ms)), at(1_000_000)).unwrap();
        assert_eq!(left(20 * 60_000), "20 minutes left", "just begun");
        assert_eq!(left(18 * 60_000 + 1), "19 minutes left", "rounded");
        assert_eq!(left(30_000), "1 minute left", "the last one");
        assert_eq!(left(-1), "The time is up", "over");
        assert_eq!(time_left(None, at(5)), None, "after a restart");
    }
}
