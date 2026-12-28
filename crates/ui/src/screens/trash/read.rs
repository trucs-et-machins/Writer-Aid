//! One trashed page (`/trash/:id`) and its snapshots, to read only: everything written on it
//! as plain text, symbols and comments included. Typing is not possible, so nothing restores
//! it by accident.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, IntoView, Memo, RwSignal, Set,
    StoredValue, With, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_navigate, use_params_map};
use wa_api::{
    ApiError, ReadTrash, SnapshotInfo, TrashEntry, TrashReading, TrashText, TrashedBelow,
};
use wa_domain::{PageId, SnapshotId};

use super::actions::restore;
use super::ask::{Asked, DeleteDialog};
use super::row::badge;
use super::text::{also, meta, place};
use super::{HREF, follow, is_latest, next};
use crate::clock;
use crate::components::{Button, ButtonStyle, Chip, ChipStyle, EmptyState, ListItem, TopBar};
use crate::screens::PaneBody;
use crate::screens::page::page_id;
use crate::screens::page::text::{shown_title, words};
use crate::screens::search::kit::kind_icon;
use crate::state::{AppState, use_app};

/// What the screen holds.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Loaded {
    /// The first answer has not come.
    Waiting,
    /// The page is not in the trash.
    Missing,
    /// The page, or the snapshot asked for.
    Found(Box<TrashReading>),
}

impl Loaded {
    /// What the top bar says.
    fn title(&self) -> String {
        match self {
            Self::Found(found) => shown_title(&found.entry.title),
            Self::Waiting | Self::Missing => "Trash".to_owned(),
        }
    }
}

/// The reading screen.
#[component]
pub fn TrashPageScreen() -> impl IntoView {
    let app = use_app();
    let params = use_params_map();
    let id = Memo::new(move |_| params.with(|it| it.get("id")).as_deref().and_then(page_id));
    let snapshot = RwSignal::new(None::<(PageId, SnapshotId)>);
    let loaded = RwSignal::new(Loaded::Waiting);
    let asked = RwSignal::new(None::<Asked>);
    reload(app, id, snapshot, loaded);
    let title = move || loaded.with(Loaded::title);
    let navigate = use_navigate();
    let leave = StoredValue::new_local(move || navigate(HREF, NavigateOptions::default()));
    let gone = move |()| {
        use leptos::prelude::WithValue as _;
        leave.try_with_value(|go| go());
    };
    let body = move || match loaded.get() {
        Loaded::Waiting => {
            EitherOf3::A(view! { <p class="wa-trash__count">"Opening the page…"</p> })
        },
        Loaded::Missing => EitherOf3::B(view! {
            <EmptyState icon="delete" title="Not in the trash" body="This page was restored or deleted.">
                <a class="wa-btn wa-btn--tonal" href=HREF>"Open the trash"</a>
            </EmptyState>
        }),
        Loaded::Found(found) => {
            let TrashReading {
                entry,
                text,
                snapshots,
                below,
            } = *found;
            let versions = versions(entry.id, snapshots, snapshot);
            EitherOf3::C(view! {
                {head(app, entry, asked, gone)}
                {versions}
                {written(text)}
                {under(below)}
            })
        },
    };
    view! {
        <TopBar title=title overline="In the trash" back=HREF />
        <PaneBody>
            <div class="wa-trash">{body}</div>
        </PaneBody>
        <DeleteDialog asked=asked on_done=gone />
    }
}

/// The page and its snapshots, to choose which one is shown; nothing without snapshots.
fn versions(
    page: PageId,
    snapshots: Vec<SnapshotInfo>,
    shown: RwSignal<Option<(PageId, SnapshotId)>>,
) -> Option<impl IntoView> {
    let picked = shown.get().filter(|(of, _)| *of == page);
    let picked = picked.map(|(_, snapshot)| snapshot);
    (!snapshots.is_empty()).then(|| {
        let chips = snapshots.into_iter().map(|it| {
            let label = format!("{} · {}", it.label, clock::ago(clock::now(), it.taken));
            view! {
                <Chip variant=ChipStyle::Filter selected=picked == Some(it.id) on:click=move |_| shown.set(Some((page, it.id)))>
                    {label}
                </Chip>
            }
        });
        view! {
            <div class="wa-trash__versions">
                <Chip variant=ChipStyle::Filter selected=picked.is_none() on:click=move |_| shown.set(None)>"The page"</Chip>
                {chips.collect_view()}
            </div>
        }
    })
}

/// Reads the page the address names, again when pages change or a sync round ends.
fn reload(
    app: AppState,
    id: Memo<Option<PageId>>,
    snapshot: RwSignal<Option<(PageId, SnapshotId)>>,
    loaded: RwSignal<Loaded>,
) {
    let latest = StoredValue::new(0_u64);
    follow(app, move || {
        let ticket = next(latest);
        let Some(id) = id.get() else {
            loaded.set(Loaded::Missing);
            return;
        };
        let wanted = snapshot.get().filter(|(page, _)| *page == id);
        let call = ReadTrash {
            id,
            snapshot: wanted.map(|(_, one)| one),
        };
        spawn_local(async move {
            let reply = app.call(&call).await;
            if !is_latest(latest, ticket) {
                return;
            }
            match reply {
                Ok(found) => loaded.set(Loaded::Found(Box::new(found))),
                Err(ApiError::NotFound) if call.snapshot.is_some() => snapshot.set(None),
                Err(ApiError::NotFound) => loaded.set(Loaded::Missing),
                Err(error) => app.toasts.error(&error),
            }
        });
    });
}

/// What the page is, where it was, and the two things to do with it.
fn head(
    app: AppState,
    entry: TrashEntry,
    asked: RwSignal<Option<Asked>>,
    gone: impl Fn(()) + Copy + 'static,
) -> impl IntoView {
    let to_restore = entry.clone();
    let facts = view! {
        <p class="wa-trash__place">{meta(&entry, clock::now())}{badge(&entry)}</p>
        <p class="wa-trash__place">{place(&entry)}</p>
        {also(&entry).map(|line| view! { <p class="wa-trash__place">{line}</p> })}
    };
    view! {
        <header class="wa-trash__about">
            {facts}
            <div class="wa-trash__choices">
                <Button variant=ButtonStyle::Tonal icon="restore_from_trash" on:click=move |_| restore(app, to_restore.clone(), move || gone(()))>
                    "Restore"
                </Button>
                <Button variant=ButtonStyle::Text icon="delete" class="wa-btn--danger" on:click=move |_| asked.set(Some(Asked::One(Box::new(entry.clone()))))>
                    "Delete for good…"
                </Button>
            </div>
        </header>
    }
}

/// Everything written: title, sheet and text.
fn written(text: TrashText) -> impl IntoView {
    let line = |label: &'static str, value: String| {
        (!value.trim().is_empty()).then(|| (label.to_owned(), value))
    };
    let known = [
        line("Synopsis", text.synopsis),
        line("Also called", text.aliases.join(", ")),
        line("Tags", text.tags.join(", ")),
    ];
    let rows: Vec<(String, String)> = known.into_iter().flatten().chain(text.fields).collect();
    let sheet = (!rows.is_empty()).then(|| {
        let rows = rows
            .into_iter()
            .map(|(label, value)| view! { <div><dt>{label}</dt><dd>{value}</dd></div> });
        view! { <dl class="wa-trash__sheet">{rows.collect_view()}</dl> }
    });
    let body = if text.body.trim().is_empty() {
        leptos::either::Either::Left(
            view! { <p class="wa-trash__place">"No text on this page."</p> },
        )
    } else {
        leptos::either::Either::Right(view! { <div class="wa-trash__body">{text.body}</div> })
    };
    view! {
        <article class="wa-trash__paper">
            <h2 class="wa-trash__heading">{shown_title(&text.title)}</h2>
            {sheet}
            {body}
        </article>
    }
}

/// The trashed pages below, each to read or restore on its own.
fn under(below: Vec<TrashedBelow>) -> Option<impl IntoView> {
    (!below.is_empty()).then(|| {
        let rows = below.into_iter().map(|page| {
            let line = if page.together {
                words(page.words)
            } else {
                format!("{} · trashed at another time", words(page.words))
            };
            view! {
                <ListItem
                    headline=shown_title(&page.title)
                    supporting=line
                    icon=kind_icon(page.kind.as_str())
                    href=format!("{HREF}/{}", page.id)
                />
            }
        });
        view! {
            <h2 class="wa-trash__heading">"Below it, also in the trash"</h2>
            <div class="wa-list wa-list--inset">{rows.collect_view()}</div>
        }
    })
}
