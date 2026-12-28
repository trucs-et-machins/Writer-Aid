//! The demo's `?trash`: a few pages already in the trash, a day or more apart: a scene, then
//! its chapter; a conflict copy; a character; a capture. `?trash=one|all` also opens the
//! question before a deletion.

use wa_api::{
    Capture, CreatePage, PurgePage, Request, RestorePage, SaveBody, TakeSnapshot, TrashPage,
};
use wa_domain::{KindKey, PageId, Timestamp};
use wa_workspace::{MemoryStore, Workspace, demo_page_id};

const DAY_MS: i64 = 86_400_000;
const COPY: &str = "Fog Market (conflict copy)";
const COPIED: &str = "The market opened at the turn of the tide, and *nobody* sold fish. \
    %%check: was it Thursday?%% Corvin bought a lantern he could not afford.";

/// With `?trash`, fills the trash, or empties it (`?trash=empty`; the demo starts with one page in it).
/// What cannot be done is left out: this is only a picture.
pub fn fill(world: Option<&mut Workspace<MemoryStore>>, now: Timestamp) {
    let search = crate::start::search();
    let Some(world) = world.filter(|_| crate::start::pairs(&search).any(|pair| pair.0 == "trash"))
    else {
        return;
    };
    if crate::start::pairs(&search).any(|pair| pair == ("trash", "empty")) {
        let id = demo_page_id("pell");
        let _gone = ask(world, &PurgePage { id, seen: None }, now);
        return;
    }
    let _shown_as_far_as_it_goes = staged(world, now);
}

fn staged(world: &mut Workspace<MemoryStore>, now: Timestamp) -> Option<()> {
    let pell = demo_page_id("pell");
    ask(world, &RestorePage { id: pell }, now)?;
    let ago = |days: i64| Timestamp::from_millis(now.millis().saturating_sub(days * DAY_MS));
    for (key, label, days) in [
        ("s_light", "Before the storm", 30),
        ("s_light", "Draft 1", 21),
        ("s_flats", "Draft 1", 21),
    ] {
        let label = label.to_owned();
        let id = demo_page_id(key);
        ask(world, &TakeSnapshot { id, label }, ago(days))?;
    }
    let copy = CreatePage {
        kind: KindKey::new("scene").ok()?,
        title: COPY.to_owned(),
        parent: Some(demo_page_id("ch3")),
        after: Some(demo_page_id("s_harbor")),
    };
    let copy: PageId = serde_json::from_value(ask(world, &copy, ago(5))?).ok()?;
    let call = SaveBody {
        id: copy,
        body: COPIED.to_owned(),
        base: String::new(),
    };
    ask(world, &call, ago(5))?;
    let id = copy;
    let view =
        serde_json::from_value::<wa_api::PageView>(ask(world, &wa_api::GetPage { id }, ago(5))?);
    let base = wa_api::EditableMeta::of(&view.ok()?.page.meta);
    let mut meta = base.clone();
    meta.tags.push(wa_api::saving::CONFLICT_TAG.to_owned());
    ask(world, &wa_api::SaveMeta { id, meta, base }, ago(5))?;
    let text = "A town that sells its fog by the jar".to_owned();
    let line: PageId = serde_json::from_value(ask(world, &Capture { text }, ago(9))?).ok()?;
    for (page, days) in [
        (line, 8),
        (demo_page_id("s_light"), 6),
        (copy, 4),
        (pell, 2),
        (demo_page_id("ch4"), 1),
    ] {
        ask(world, &TrashPage { id: page }, ago(days))?;
    }
    Some(())
}

fn ask<C: wa_api::Call>(
    world: &mut Workspace<MemoryStore>,
    call: &C,
    at: Timestamp,
) -> Option<serde_json::Value> {
    world.handle(&Request::new(call).ok()?, at).ok()
}
