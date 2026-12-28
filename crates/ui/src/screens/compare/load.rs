//! The comparison an address asks for: read, and read again when something changes.

use std::sync::Arc;

use leptos::prelude::{
    Get, GetUntracked, Memo, RwSignal, Set, StoredValue, With, WithUntracked, on_cleanup,
};
use leptos::task::spawn_local;
use leptos_router::hooks::{use_location, use_params_map};
use wa_api::{ApiError, CompareSnapshot, ListSnapshots, SnapshotCompared, SnapshotInfo};
use wa_domain::PageId;

use super::pick::{Picked, snapshot_id};
use crate::backend::LocalFuture;
use crate::screens::page::{page_id, saver};
use crate::screens::search::kit::raw_param;
use crate::screens::trash::{follow, is_latest, next};
use crate::state::{AppState, use_app};

/// A comparison on screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shown {
    /// The versions compared.
    pub picked: Picked,
    /// What differs.
    pub found: Arc<SnapshotCompared>,
    /// Every snapshot of the page, newest first.
    pub list: Vec<SnapshotInfo>,
    /// Some writing on the page could not be saved, so it is not in the comparison.
    pub unsaved: bool,
}

/// What the screen holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loaded {
    /// The first answer has not come.
    Waiting,
    /// The page or the snapshot is gone.
    Missing,
    /// It could not be read; the writer was told why.
    Failed,
    /// Two versions compared.
    Found(Shown),
}

/// What an address names, as written there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    /// The page.
    pub page: Option<PageId>,
    /// Its snapshot.
    pub snapshot: String,
    /// The other snapshot.
    pub with: Option<String>,
}

/// The address on screen; leaving the page screens frees the app's current page.
pub fn address() -> Memo<Address> {
    let app = use_app();
    let params = use_params_map();
    let location = use_location();
    let path = location.pathname;
    on_cleanup(move || {
        if !path.get_untracked().starts_with("/page/") {
            app.current_page.set(None);
        }
    });
    Memo::new(move |_| Address {
        page: params.with(|it| it.get("id")).as_deref().and_then(page_id),
        snapshot: params.with(|it| it.get("snapshot")).unwrap_or_default(),
        with: raw_param(&location.search.get(), "with").map(str::to_owned),
    })
}

/// Compares what the address names, again when pages change or a sync round ends. What the page
/// screen still had to save is saved first.
pub fn load(app: AppState, address: Memo<Address>, loaded: RwSignal<Loaded>) {
    let latest = StoredValue::new(0_u64);
    follow(app, move || {
        let ticket = next(latest);
        let asked = address.get();
        spawn_local(async move {
            saver::settled().await;
            let reply = compared(app, asked).await;
            if !is_latest(latest, ticket) {
                return;
            }
            let now = match reply {
                Ok(shown) => shown.map_or(Loaded::Missing, Loaded::Found),
                Err(ApiError::NotFound) => Loaded::Missing,
                Err(error) => {
                    app.toasts.error(&error);
                    if loaded.with_untracked(|shown| *shown != Loaded::Waiting) {
                        return;
                    }
                    Loaded::Failed
                },
            };
            if loaded.with_untracked(|shown| *shown != now) {
                loaded.set(now);
            }
        });
    });
}

/// The comparison an address asks for; `None` if it names no page or snapshot.
fn compared(app: AppState, asked: Address) -> LocalFuture<Result<Option<Shown>, ApiError>> {
    Box::pin(async move {
        let Some(page) = asked.page else {
            return Ok(None);
        };
        let list = app.call(&ListSnapshots { id: page }).await?;
        let Some(snapshot) = snapshot_id(&list, &asked.snapshot) else {
            return Ok(None);
        };
        let with = asked.with.and_then(|raw| snapshot_id(&list, &raw));
        let call = CompareSnapshot {
            page,
            snapshot,
            with,
        };
        let found = app.call(&call).await?;
        Ok(Some(Shown {
            picked: Picked {
                page,
                snapshot,
                with,
            },
            found: Arc::new(found),
            list,
            unsaved: with.is_none() && saver::unsaved(page),
        }))
    })
}
