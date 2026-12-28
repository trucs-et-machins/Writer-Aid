//! Counters of changes made on this device, so the binder, the wiki, the snapshot and
//! relationship lists reload after the writing screens save, create, move, trash, snapshot
//! or relate something.
//!
//! They live outside every component: the binder pane and the page screen are siblings.

use leptos::prelude::{ArcRwSignal, Get, GetUntracked, Memo, Set, Track, Update, With};
use wa_domain::{PageId, Status};

use crate::state::AppState;

thread_local! {
    static PAGES: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static SNAPSHOTS: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static RELATIONS: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static BUSY: ArcRwSignal<bool> = ArcRwSignal::new(false);
    static REFRESH: ArcRwSignal<u64> = ArcRwSignal::new(0);
    static SHOW: ArcRwSignal<Option<Show>> = ArcRwSignal::new(None);
    static STATUS: ArcRwSignal<Option<(PageId, Status)>> = ArcRwSignal::new(None);
}

/// What the page screen should show after a split, a merge or its undo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Show {
    /// The page to leave if it is on screen: split, or in the trash now.
    pub leave: Option<PageId>,
    /// The page to go to instead, or to show again if it is on screen.
    pub to: PageId,
    /// Where to put its cursor, as a UTF-8 byte offset.
    pub at: Option<u32>,
}

/// Says that pages changed.
pub fn bump() {
    PAGES.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The page change count (tracked): read it in an effect to reload when pages change.
pub fn track() -> u64 {
    PAGES.with(Get::get)
}

/// Says that snapshots were taken or restored.
pub fn bump_snapshots() {
    SNAPSHOTS.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The snapshot change count (tracked).
pub fn track_snapshots() -> u64 {
    SNAPSHOTS.with(Get::get)
}

/// Says that relationships were added, changed or removed.
pub fn bump_relations() {
    RELATIONS.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// The relationship change count (tracked).
pub fn track_relations() -> u64 {
    RELATIONS.with(Get::get)
}

/// Follows everything a view of story time shows: pages, relationships and, through the
/// answered effect, what a sync round brought. Call it in the component, the answer in an
/// effect.
pub fn story(app: AppState) -> impl Fn() + Copy + 'static {
    let synced = Memo::new(move |_| app.sync.with(|sync| sync.as_ref()?.last_success));
    move || {
        track();
        track_relations();
        synced.track();
    }
}

/// Asks the page screen to set the status of the page it shows (so its own copy of the
/// metadata stays current).
pub fn ask_status(id: PageId, status: Status) {
    STATUS.with(|asked| asked.set(Some((id, status))));
}

/// The status change asked for, taken (tracked).
pub fn take_status() -> Option<(PageId, Status)> {
    STATUS.with(|asked| {
        let wanted = asked.get();
        if wanted.is_some() {
            asked.set(None);
        }
        wanted
    })
}

/// Says whether a split, a merge or a replacement is on its way: nothing can be typed meanwhile.
pub fn set_busy(busy: bool) {
    BUSY.with(|shown| shown.set(busy));
}

/// Whether a split or merge is on its way (tracked).
pub fn busy() -> bool {
    BUSY.with(Get::get)
}

/// Whether a split or merge is on its way (untracked).
pub fn is_busy() -> bool {
    BUSY.with(GetUntracked::get_untracked)
}

/// Asks the page screen, if there is one, to follow a split, a merge or its undo. Any page
/// on screen is looked up again: its links may have changed.
pub fn ask_show(show: Show) {
    SHOW.with(|asked| asked.set(Some(show)));
}

/// Asks the page screen, if there is one, to look its page up again: something changed the
/// text behind the editor.
pub fn ask_refresh() {
    REFRESH.with(|count| count.update(|count| *count = count.wrapping_add(1)));
}

/// How often that was asked (tracked).
pub fn track_refresh() -> u64 {
    REFRESH.with(Get::get)
}

/// The newest of these requests, taken (tracked).
pub fn take_show() -> Option<Show> {
    SHOW.with(|asked| {
        let wanted = asked.get();
        if wanted.is_some() {
            asked.set(None);
        }
        wanted
    })
}
