//! "Keep only mine" (WB-38): shown while more than one passphrase opens the vault, as after a
//! recovery that had to rebuild the vault's header. One step retires every other one.
//!
//! `?rekey=passphrases` shows the row in the demo, `?rekey=keepmine` opens the dialog.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, GlobalAttributes, IntoView,
    RwSignal, Set, Show, Signal, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, KeepOnlyMine, RekeyStatus, RekeyStep};

use super::row::Row;
use crate::components::{Button, ButtonStyle, Dialog, FieldKind, TextField};
use crate::state::attempt::reason;
use crate::state::use_app;

/// The row, while it applies, and its dialog.
#[component]
pub fn KeepMine(
    /// The vault's passphrases and key generation.
    status: RwSignal<RekeyStatus>,
    /// Whether the dialog is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    let several = move || status.get().passphrases > 1 && status.get().step == RekeyStep::Idle;
    let rekeyed = move || status.get().rekeyed;
    view! {
        <Show when=several>
            <Row title=Signal::derive(move || title(status.get().passphrases)) detail=Signal::derive(move || detail(rekeyed()).to_owned())>
                <Show when=rekeyed>
                    <Button variant=ButtonStyle::Tonal icon="lock" on:click=move |_| open.set(true)>"Keep only mine…"</Button>
                </Show>
            </Row>
        </Show>
        <KeepDialog status=status open=open />
    }
}

/// "2 passphrases open this vault".
fn title(count: u32) -> String {
    format!("{count} passphrases open this vault")
}

/// Why that can be, and what to do about it.
const fn detail(rekeyed: bool) -> &'static str {
    if rekeyed {
        "It happens after a recovery, or when two devices change it at once. If one was lost or somebody knows it, keep only yours."
    } else {
        "It happens after a recovery, or when two devices change it at once. To shut the others out, change the passphrase above."
    }
}

/// Asks for the passphrase to keep, then retires the others.
#[component]
fn KeepDialog(status: RwSignal<RekeyStatus>, open: RwSignal<bool>) -> impl IntoView {
    let app = use_app();
    let typed = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let close = move || {
        open.set(false);
        typed.set(String::new());
        error.set(None);
    };
    let keep = move |_| {
        let current = typed.get_untracked();
        if current.is_empty() || busy.get_untracked() {
            error.set(Some("Type the passphrase to keep.".to_owned()));
            return;
        }
        error.set(None);
        busy.set(true);
        spawn_local(async move {
            match app.call(&KeepOnlyMine { current }).await {
                Ok(found) => {
                    status.set(found);
                    close();
                    app.toasts.show(
                        "Only your passphrase opens this vault now. Fingerprint unlock is off.",
                    );
                },
                Err(ApiError::BadSecret) => {
                    error.set(Some("That passphrase does not open this vault.".to_owned()));
                },
                Err(other) => error.set(Some(reason(&other))),
            }
            busy.set(false);
        });
    };
    view! {
        <Dialog open=open headline="Keep only your passphrase?" icon="lock">
            <p class="wa-dialog__body">"Type the passphrase you want to keep. Every other one stops opening this vault, on each device once it syncs. A device you unlock with another one will need this one."</p>
            <p class="wa-dialog__body">"Your 24 recovery words stay the same. Fingerprint unlock turns off."</p>
            <TextField label="Passphrase to keep" value=typed kind=FieldKind::Password autocomplete="off" autofocus=true />
            {move || error.get().map(|text| view! { <p class="wa-attempt__error" role="alert">{text}</p> })}
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| close()>"Cancel"</Button>
                <Button variant=ButtonStyle::Text attr:disabled=move || busy.get() on:click=keep>"Keep only mine"</Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use super::{detail, title};

    #[test]
    fn the_row_counts_and_points_a_vault_never_rekeyed_to_the_change() {
        assert_eq!(title(2), "2 passphrases open this vault");
        assert!(detail(true).ends_with("keep only yours."));
        assert!(detail(false).ends_with("change the passphrase above."));
    }
}
