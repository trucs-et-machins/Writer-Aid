//! Opening what Enter chose: a page, or a new note.

use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use wa_api::CreatePage;
use wa_domain::{KindKey, builtin};

use super::{Choice, Failed};
use crate::screens::search::kit::page_href;
use crate::state::AppState;

/// Opens a choice: goes to the page, or creates the note and goes there.
pub fn open_choice(
    app: AppState,
    navigate: impl Fn(&str, NavigateOptions) + 'static,
    choice: Choice,
    failed: Failed,
) {
    match choice {
        Choice::Page(id) => navigate(&page_href(id), NavigateOptions::default()),
        Choice::Create(title) => spawn_local(async move {
            let Ok(kind) = KindKey::new(builtin::NOTE) else {
                return;
            };
            let call = CreatePage {
                kind,
                title,
                parent: None,
                after: None,
            };
            match app.call(&call).await {
                Ok(id) => {
                    app.refresh_titles();
                    app.toasts.show("Created a new note.");
                    navigate(&page_href(id), NavigateOptions::default());
                },
                Err(error) => {
                    failed();
                    app.toasts.error(&error);
                },
            }
        }),
    }
}
