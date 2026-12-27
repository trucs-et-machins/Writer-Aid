//! How far the cleaning of a large picture is: which `picture` event belongs to this import, and
//! what the dialog shows for it.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoView, Memo,
    UpdateValue, With, WithValue, component, view,
};
use wa_api::PictureProgress;

use super::{ImportFlow, words};
use crate::state::{PictureHeard, use_picture_heard};

/// The percent to show for the import that took the pick `importing`: only an event of that
/// import counts, so a late one of an earlier import never moves the bar.
pub fn percent_of(heard: Option<&PictureProgress>, importing: Option<&str>) -> Option<u8> {
    let heard = heard?;
    (importing? == heard.token).then(|| heard.percent.min(100))
}

/// Names the pick `flow` imports now, so only its progress is shown.
pub fn expect(flow: ImportFlow, token: String) {
    flow.hold.update_value(|hold| hold.importing = Some(token));
}

/// The two lines and the bar of the preparing step. Without a percent the bar only moves.
#[component]
pub fn Preparing(
    /// The flow whose import this shows.
    flow: ImportFlow,
) -> impl IntoView {
    let PictureHeard(heard) = use_picture_heard();
    let percent = Memo::new(move |_| {
        heard.with(|heard| {
            flow.hold
                .with_value(|hold| percent_of(heard.as_ref(), hold.importing.as_deref()))
        })
    });
    let line = Memo::new(move |_| words::preparing(percent.get()));
    view! {
        <p class="wa-dialog__body" role="status">{move || line.get()}</p>
        <p class="wa-dialog__body">{words::PREPARING_WAIT}</p>
        <progress
            class="wa-import__bar"
            aria-label=words::PREPARING
            max="100"
            value=move || percent.get().map(|percent| percent.to_string())
        ></progress>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PictureProgress;

    use super::percent_of;

    fn heard(token: &str, percent: u8) -> PictureProgress {
        PictureProgress {
            token: token.to_owned(),
            percent,
        }
    }

    #[test]
    fn the_event_of_this_import_moves_the_bar() {
        assert_eq!(percent_of(Some(&heard("b", 40)), Some("b")), Some(40));
        assert_eq!(percent_of(Some(&heard("b", 200)), Some("b")), Some(100));
    }

    #[test]
    fn a_late_event_of_an_earlier_import_moves_nothing() {
        assert_eq!(percent_of(Some(&heard("a", 90)), Some("b")), None);
        assert_eq!(
            percent_of(Some(&heard("a", 90)), None),
            None,
            "nor after a cancel"
        );
        assert_eq!(percent_of(None, Some("b")), None, "nothing heard yet");
    }
}
