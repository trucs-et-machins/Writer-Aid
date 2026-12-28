//! Which two versions are compared: from the address, changed with two menus.

use leptos::prelude::{
    AriaAttributes, Callable, Callback, ClassAttribute, CollectView, ElementChild, IntoView,
    OnAttribute, PropAttribute, event_target_value, view,
};
use wa_api::SnapshotInfo;
use wa_domain::{PageId, SnapshotId};

use crate::clock;

/// The versions an address asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Picked {
    /// The page.
    pub page: PageId,
    /// Its snapshot.
    pub snapshot: SnapshotId,
    /// Another snapshot, instead of the page as it is now.
    pub with: Option<SnapshotId>,
}

impl Picked {
    /// The address that shows it.
    pub fn href(self) -> String {
        let with = self
            .with
            .map_or_else(String::new, |id| format!("?with={id}"));
        format!("/page/{}/compare/{}{with}", self.page, self.snapshot)
    }

    /// The same with another older version. A newer one that is not newer any more goes.
    fn from(self, snapshot: SnapshotId, list: &[SnapshotInfo]) -> Self {
        let with = self
            .with
            .filter(|with| newer(list, snapshot).iter().any(|it| it.id == *with));
        Self {
            snapshot,
            with,
            ..self
        }
    }
}

/// The snapshot `raw` names: an id, or in the demo `demo:<n>`, the nth of the list from 0.
pub fn snapshot_id(list: &[SnapshotInfo], raw: &str) -> Option<SnapshotId> {
    let nth = raw.strip_prefix("demo:").filter(|_| cfg!(feature = "demo"));
    if let Some(at) = nth.and_then(|at| at.parse::<usize>().ok()) {
        return list.get(at).map(|it| it.id);
    }
    raw.parse().ok()
}

/// The snapshots taken after `snapshot`, in a list that is newest first.
fn newer(list: &[SnapshotInfo], snapshot: SnapshotId) -> &[SnapshotInfo] {
    let at = list.iter().position(|it| it.id == snapshot);
    at.and_then(|at| list.get(..at)).unwrap_or_default()
}

/// "Draft 1 · 3 days ago".
fn name(info: &SnapshotInfo) -> String {
    format!("{} · {}", info.label, clock::ago(clock::now(), info.taken))
}

/// The two menus: from which snapshot, to the page now or a newer snapshot.
pub fn menus(picked: Picked, list: Vec<SnapshotInfo>, choose: Callback<Picked>) -> impl IntoView {
    let option = |info: &SnapshotInfo, on: bool| {
        view! { <option value=info.id.to_string() selected=on>{name(info)}</option> }
    };
    let older = list.iter().map(|it| option(it, it.id == picked.snapshot));
    let older = older.collect_view();
    let later = newer(&list, picked.snapshot).iter();
    let later = later.map(|it| option(it, Some(it.id) == picked.with));
    let later = later.collect_view();
    let from = move |event| {
        if let Ok(id) = event_target_value(&event).parse::<SnapshotId>() {
            choose.run(picked.from(id, &list));
        }
    };
    let to = move |event| {
        let with = event_target_value(&event).parse::<SnapshotId>().ok();
        choose.run(Picked { with, ..picked });
    };
    let now = picked
        .with
        .map_or_else(|| "now".to_owned(), |id| id.to_string());
    view! {
        <div class="wa-compare__pick">
            <label class="wa-compare__version">
                <span>"From"</span>
                <select class="wa-select" aria-label="Older version" prop:value=picked.snapshot.to_string() on:change=from>{older}</select>
            </label>
            <label class="wa-compare__version">
                <span>"to"</span>
                <select class="wa-select" aria-label="Newer version" prop:value=now on:change=to>
                    <option value="now" selected=picked.with.is_none()>"The page now"</option>
                    {later}
                </select>
            </label>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use wa_api::SnapshotInfo;
    use wa_domain::{PageId, SnapshotId, Timestamp};

    use super::{Picked, newer, snapshot_id};

    fn id(n: u8) -> SnapshotId {
        SnapshotId::from_bytes([n; 16])
    }

    /// Three snapshots, newest first: 3, 2, 1.
    fn list() -> Vec<SnapshotInfo> {
        let info = |n: u8| SnapshotInfo {
            id: id(n),
            label: "Snapshot".to_owned(),
            taken: Timestamp::from_millis(i64::from(n)),
            words: 0,
        };
        [3, 2, 1].map(info).to_vec()
    }

    #[test]
    fn the_newer_version_is_always_newer() {
        let list = list();
        assert_eq!(newer(&list, id(1)).len(), 2);
        assert!(newer(&list, id(3)).is_empty() && newer(&list, id(9)).is_empty());
        let page = PageId::from_bytes([7; 16]);
        let picked = Picked {
            page,
            snapshot: id(1),
            with: Some(id(2)),
        };
        assert_eq!(picked.from(id(2), &list).with, None, "not with itself");
        let far = Picked {
            with: Some(id(3)),
            ..picked
        };
        assert_eq!(far.from(id(2), &list).with, Some(id(3)), "still newer");
    }

    #[test]
    fn addresses_name_both() {
        let page = PageId::from_bytes([7; 16]);
        let now = Picked {
            page,
            snapshot: id(1),
            with: None,
        };
        assert_eq!(now.href(), format!("/page/{page}/compare/{}", id(1)));
        let two = Picked {
            with: Some(id(2)),
            ..now
        };
        assert_eq!(two.href(), format!("{}?with={}", now.href(), id(2)));
        assert_eq!(snapshot_id(&[], &id(1).to_string()), Some(id(1)));
        assert_eq!(snapshot_id(&list(), "nonsense"), None);
        assert_eq!(
            snapshot_id(&list(), "demo:1").is_some(),
            cfg!(feature = "demo")
        );
    }
}
