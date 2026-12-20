//! "Forget this vault on this device": the typed confirmation, the warning about what has
//! not synced, and the call. Opened from Settings › This device and from the unlock screen.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, Effect, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set,
    Update, component, view,
};
use leptos::task::spawn_local;
use wa_api::{CheckForget, FORGET_WORD, ForgetCheck, ForgetVault, RemoteKind, SyncNow};

use crate::components::{Button, ButtonStyle, Dialog, FieldKind, Icon, TextField};
use crate::state::{AppState, use_app};

/// What the dialog says about the copy elsewhere: the warning, if any, and the reassurance.
/// `locked`: the vault is locked, so only its encrypted files could be counted.
pub fn explain(check: &ForgetCheck, locked: bool) -> (Option<String>, String) {
    let place = match check.remote {
        RemoteKind::Dropbox => "Dropbox",
        RemoteKind::Folder => "your sync folder",
        RemoteKind::None => {
            return (
                Some("This device holds the only copy of this vault: forgetting it deletes your writing for good. Export a backup first, or connect sync.".to_owned()),
                "Nothing else holds this vault.".to_owned(),
            );
        },
    };
    let n = check.unsynced;
    let warning = (n > 0).then(|| match (locked, n) {
        (false, 1) => format!("1 change has not reached {place} yet and will be lost. Sync first if you can."),
        (false, _) => format!("{n} changes have not reached {place} yet and will be lost. Sync first if you can."),
        (true, 1) => format!("1 file on this device has not reached {place} yet and will be lost. Unlock and sync first if you can."),
        (true, _) => format!("{n} files on this device have not reached {place} yet and will be lost. Unlock and sync first if you can."),
    });
    let counted = if locked {
        " While it is locked, only its encrypted files can be counted, not what they hold."
    } else {
        ""
    };
    let safe = format!(
        "Your vault stays safe in {place}. To use it here again, connect to it and unlock with your passphrase.{counted}"
    );
    (warning, safe)
}

/// Checks what would be lost, then asks for the typed word. Never touches the sync place.
#[component]
pub fn ForgetDialog(
    /// Whether it is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    let app = use_app();
    let check = RwSignal::new(None::<ForgetCheck>);
    let typed = RwSignal::new(String::new());
    let asked = RwSignal::new(0_u32);
    Effect::new(move |_| {
        if open.get() {
            typed.set(String::new());
            recheck(app, check, asked);
        }
    });
    let locked = move || !app.unlocked();
    let ready =
        move || typed.get().trim().eq_ignore_ascii_case(FORGET_WORD) && check.get().is_some();
    let words = move || check.get().map(|found| explain(&found, locked()));
    let warning = move || {
        words().and_then(|(warning, _safe)| warning).map(|text| {
            view! { <p class="wa-dialog__body wa-backup__warning"><Icon name="sync_problem" /><span>{text}</span></p> }
        })
    };
    let can_sync = move || {
        !locked()
            && check
                .get()
                .is_some_and(|found| found.unsynced > 0 && found.remote != RemoteKind::None)
    };
    let sync = move |_| {
        spawn_local(async move {
            if let Err(error) = app.call(&SyncNow).await {
                app.toasts.error(&error);
            }
            recheck(app, check, asked);
        });
    };
    view! {
        <Dialog open=open headline="Forget this vault on this device?" icon="delete">
            {warning}
            <p class="wa-dialog__body">
                {move || words().map_or_else(|| "Checking what has synced…".to_owned(), |(_warning, safe)| safe)}
            </p>
            <TextField label="Type forget to confirm" value=typed kind=FieldKind::Exact autocomplete="off" />
            <div class="wa-dialog__actions">
                {move || can_sync().then(|| view! { <Button variant=ButtonStyle::Text on:click=sync>"Sync now"</Button> })}
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || !ready() on:click=move |_| forget(app, open, check, typed, asked)>"Forget"</Button>
            </div>
        </Dialog>
    }
}

/// Whether no newer check started since `request` (the one whose reply is about to be used).
const fn is_latest(asked: u32, request: u32) -> bool {
    asked == request
}

/// Whether a fresh count is the one the dialog shows: same remote and same unsynced count.
fn same_count(shown: &ForgetCheck, fresh: &ForgetCheck) -> bool {
    shown == fresh
}

/// Starts a new check and returns its number; replies to older checks are ignored.
fn next_request(asked: RwSignal<u32>) -> u32 {
    asked.update(|n| *n = n.wrapping_add(1));
    asked.get_untracked()
}

fn recheck(app: AppState, check: RwSignal<Option<ForgetCheck>>, asked: RwSignal<u32>) {
    check.set(None);
    let request = next_request(asked);
    spawn_local(async move {
        let answer = app.call(&CheckForget).await;
        if !is_latest(asked.get_untracked(), request) {
            return;
        }
        match answer {
            Ok(found) => check.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Recounts what would be lost, then forgets the vault. If the count moved since the dialog
/// showed it, shows the new count and waits for another confirmation instead.
fn forget(
    app: AppState,
    open: RwSignal<bool>,
    check: RwSignal<Option<ForgetCheck>>,
    typed: RwSignal<String>,
    asked: RwSignal<u32>,
) {
    let Some(shown) = check.get_untracked() else {
        return;
    };
    let request = next_request(asked);
    spawn_local(async move {
        let answer = app.call(&CheckForget).await;
        if !is_latest(asked.get_untracked(), request) {
            return;
        }
        let fresh = match answer {
            Ok(fresh) => fresh,
            Err(error) => {
                app.toasts.error(&error);
                return;
            },
        };
        if !same_count(&shown, &fresh) {
            check.set(Some(fresh));
            return;
        }
        let call = ForgetVault {
            confirm: typed.get_untracked(),
            lose_unsynced: fresh.unsynced > 0,
        };
        match app.call(&call).await {
            Ok(status) => {
                open.set(false);
                app.sync.set(status.sync.clone());
                app.session.set(Some(status));
                app.load_settings();
                app.toasts.show("This device forgot the vault");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
mod request_tests {
    use wa_api::{ForgetCheck, RemoteKind};

    use super::{is_latest, same_count};

    #[test]
    fn only_the_newest_check_is_used() {
        assert!(is_latest(3, 3));
        assert!(!is_latest(4, 3), "a newer check started");
    }

    #[test]
    fn a_moved_count_is_not_the_one_shown() {
        let shown = ForgetCheck {
            remote: RemoteKind::Folder,
            unsynced: 0,
        };
        let more = ForgetCheck {
            remote: RemoteKind::Folder,
            unsynced: 2,
        };
        assert!(same_count(&shown, &shown.clone()));
        assert!(!same_count(&shown, &more));
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{ForgetCheck, RemoteKind};

    use super::explain;

    #[test]
    fn the_dialog_warns_before_anything_is_lost() {
        let check = |remote, unsynced| explain(&ForgetCheck { remote, unsynced }, false);
        let (calm, safe) = check(RemoteKind::Dropbox, 0);
        assert!(calm.is_none(), "all synced");
        assert!(safe.contains("stays safe in Dropbox"), "{safe}");
        let unsynced = check(RemoteKind::Folder, 2).0.unwrap();
        assert!(
            unsynced.starts_with("2 changes have not reached"),
            "{unsynced}"
        );
        let only = check(RemoteKind::None, 9).0.unwrap();
        assert!(only.contains("only copy"), "no sync place");
    }

    #[test]
    fn while_locked_it_says_what_could_be_counted() {
        let check = |unsynced| {
            let found = ForgetCheck {
                remote: RemoteKind::Dropbox,
                unsynced,
            };
            explain(&found, true)
        };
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
}
