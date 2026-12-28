//! The demo's `?revised`: the first scene with two snapshots from earlier drafts, so that a
//! comparison has every sort of change to show.

use wa_api::{GetPage, PageView, Request, SaveBody, TakeSnapshot};
use wa_domain::{PageId, Timestamp};
use wa_workspace::{MemoryStore, Workspace, demo_page_id};

const DAY_MS: i64 = 86_400_000;

/// What the second draft said, next to what the scene says now.
const SECOND: [(&str, &str); 4] = [
    ("for four hours a day", "for a few hours each day"),
    (
        "It looked less like a building than a lantern someone had dropped and forgotten to put out.",
        "It looked like a lantern.",
    ),
    (
        "\"Faster,\" said the carter, who had stopped arguing the moment the water touched the wheels.\n\n",
        "",
    ),
    (
        "as if the book were the one who had come to meet her.\n\n",
        "as if the book were the one who had come to meet her.\n\n\
         Somewhere above them a bell rang, thinly, and stopped, as though it had thought better of it.\n\n",
    ),
];

/// The paragraph that stood further down in the drafts.
const MOVED: &str = "She did not run. Her mother had taught her";

/// With `?revised`, gives the first scene its drafts. What cannot be done is left out: this is
/// only a picture.
pub fn fill(world: Option<&mut Workspace<MemoryStore>>, now: Timestamp) {
    let search = crate::start::search();
    let wanted = crate::start::pairs(&search).any(|pair| pair.0 == "revised");
    if let Some(world) = world.filter(|_| wanted) {
        let _shown_as_far_as_it_goes = staged(world, now);
    }
}

fn staged(world: &mut Workspace<MemoryStore>, now: Timestamp) -> Option<()> {
    let id = demo_page_id("s_arrival");
    let ago = |days: i64| Timestamp::from_millis(now.millis().saturating_sub(days * DAY_MS));
    let view: PageView = serde_json::from_value(ask(world, &GetPage { id }, now)?).ok()?;
    let today = view.page.body;
    let second = earlier(&today);
    let first = second.lines().take(5).collect::<Vec<_>>().join("\n");
    write(world, id, (&today, &first), ago(30))?;
    keep(world, id, "Draft 1", ago(30))?;
    write(world, id, (&first, &second), ago(6))?;
    keep(world, id, "Before the big revision", ago(6))?;
    write(world, id, (&second, &today), ago(1))
}

/// The second draft: other words, a paragraph more and one fewer, and one at another place.
fn earlier(today: &str) -> String {
    let mut text = today.to_owned();
    for (now, then) in SECOND {
        text = text.replacen(now, then, 1);
    }
    let mut parts: Vec<&str> = text.split("\n\n").collect();
    if let Some(at) = parts.iter().position(|part| part.starts_with(MOVED)) {
        let moved = parts.remove(at);
        parts.insert(parts.len().min(at + 5), moved);
    }
    parts.join("\n\n")
}

fn write(
    world: &mut Workspace<MemoryStore>,
    id: PageId,
    (base, body): (&str, &str),
    at: Timestamp,
) -> Option<()> {
    let call = SaveBody {
        id,
        body: body.to_owned(),
        base: base.to_owned(),
    };
    ask(world, &call, at).map(|_saved| ())
}

fn keep(world: &mut Workspace<MemoryStore>, id: PageId, label: &str, at: Timestamp) -> Option<()> {
    let label = label.to_owned();
    ask(world, &TakeSnapshot { id, label }, at).map(|_id| ())
}

fn ask<C: wa_api::Call>(
    world: &mut Workspace<MemoryStore>,
    call: &C,
    at: Timestamp,
) -> Option<serde_json::Value> {
    world.handle(&Request::new(call).ok()?, at).ok()
}

#[cfg(test)]
mod tests {
    use wa_api::{CompareSnapshot, ListSnapshots, SnapshotCompared, SnapshotInfo};
    use wa_domain::{Change, Timestamp};
    use wa_workspace::{MemoryStore, Workspace, demo_page_id};

    use super::{ask, staged};

    #[test]
    fn the_demo_shows_every_sort_of_change() {
        let now = Timestamp::from_millis(1_795_687_200_000);
        let mut world = Workspace::demo(MemoryStore::default(), now).unwrap();
        staged(&mut world, now).unwrap();
        let page = demo_page_id("s_arrival");
        let list = ask(&mut world, &ListSnapshots { id: page }, now).unwrap();
        let list: Vec<SnapshotInfo> = serde_json::from_value(list).unwrap();
        assert_eq!(list.len(), 2);
        let call = CompareSnapshot {
            page,
            snapshot: list[0].id,
            with: None,
        };
        let found = ask(&mut world, &call, now).unwrap();
        let found: SnapshotCompared = serde_json::from_value(found).unwrap();
        let has = |of: fn(&Change) -> bool| found.text.passages.iter().any(|it| of(&it.change));
        assert!(has(|it| *it == Change::Reworded), "changed");
        assert!(has(|it| *it == Change::Added), "added");
        assert!(has(|it| *it == Change::Removed), "removed");
        assert!(has(|it| matches!(it, Change::MovedHere(_))), "moved");
    }
}
