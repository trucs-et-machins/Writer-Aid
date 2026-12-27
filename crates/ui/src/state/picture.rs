//! The latest `picture` event of the app: how far the cleaning of an imported picture is. Get it
//! with [`use_picture_heard`].

use leptos::prelude::{RwSignal, provide_context, use_context};
use wa_api::PictureProgress;

/// The latest `picture` event, whichever import it belongs to; none before the first.
#[derive(Clone, Copy, Debug)]
pub struct PictureHeard(pub RwSignal<Option<PictureProgress>>);

/// The latest event from context, made on first use (as the app starts).
pub fn use_picture_heard() -> PictureHeard {
    use_context::<PictureHeard>().unwrap_or_else(|| {
        let made = PictureHeard(RwSignal::new(None));
        provide_context(made);
        made
    })
}
