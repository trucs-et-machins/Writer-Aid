//! "Keep long cuts" (ADR 0037): the darlings jar of this device, on or off. Turning it off
//! asks whether what it holds goes too.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set, Signal,
    With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{CutList, ListCuts};

use super::row::SwitchRow;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::screens::cuts::actions::empty;
use crate::screens::cuts::text::emptying;
use crate::state::{AppState, use_app};

/// Whether to ask about the jar once the switch is off: only if it still is, and there is
/// something in the jar.
const fn asks(keep: bool, jar: &CutList) -> bool {
    !keep && (!jar.cuts.is_empty() || jar.unreadable > 0)
}

/// The switch and its question.
#[component]
pub fn CutsRow() -> impl IntoView {
    let app = use_app();
    let jar = RwSignal::new(CutList::default());
    let asking = RwSignal::new(false);
    view! {
        <SwitchRow
            title="Keep long cuts"
            detail="When more than 40 words leave a page, they wait under Trash › Cuts for 90 days on which you open the app. On this device only."
            checked=Signal::derive(move || app.settings.with(|s| s.cuts.keep))
            on_toggle=move |on| {
                app.edit_settings(|s| s.cuts.keep = on);
                if !on {
                    look(app, jar, asking);
                }
            }
        />
        <EmptyToo open=asking jar=jar />
    }
}

/// Looks what the jar holds, and asks about it.
fn look(app: AppState, jar: RwSignal<CutList>, asking: RwSignal<bool>) {
    spawn_local(async move {
        match app.call(&ListCuts).await {
            Ok(held) => {
                if asks(app.settings.get_untracked().cuts.keep, &held) {
                    let _asked = (jar.try_set(held), asking.try_set(true));
                }
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// "Empty the jar too?"; closing it keeps the cuts.
#[component]
fn EmptyToo(
    /// Whether it is open.
    open: RwSignal<bool>,
    /// What the jar holds.
    jar: RwSignal<CutList>,
) -> impl IntoView {
    let app = use_app();
    let busy = RwSignal::new(false);
    let remove = move |_| {
        if !busy.get_untracked() {
            busy.set(true);
            empty(app, move || {
                let _closed = (busy.try_set(false), open.try_set(false));
            });
        }
    };
    view! {
        <Dialog open=open headline="Empty the jar too?" icon="delete">
            <p class="wa-dialog__body">"New cuts are not kept any more. Those already in the jar stay until their 90 days are over, unless you empty it."</p>
            <p class="wa-dialog__body">{move || jar.with(emptying)}" They are only on this device. This cannot be undone."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Keep them"</Button>
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || busy.get() on:click=remove>
                    "Empty the jar"
                </Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{CutList, CutPage};

    use super::asks;
    use crate::screens::cuts::text::tests::cut;

    #[test]
    fn turning_it_off_asks_only_about_a_jar_that_holds_something() {
        let full = CutList {
            cuts: vec![cut(CutPage::Here)],
            unreadable: 0,
        };
        let damaged = CutList {
            unreadable: 1,
            ..CutList::default()
        };
        assert!(asks(false, &full) && asks(false, &damaged));
        assert!(!asks(false, &CutList::default()), "nothing to ask about");
        assert!(!asks(true, &full), "turned on again meanwhile");
    }
}
