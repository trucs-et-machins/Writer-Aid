//! The demo's `?cuts`: a few made-up passages already in the darlings jar.
//!
//! They are cut on different days, by saving pages as the editor does. `?cuts=ask` also opens the question before the jar
//! is emptied; `?cuts=unreadable` pretends that two more files could not be read.
//!
//! The second oldest cut has lost its place, so putting it back asks first; the page of the
//! second newest is in the trash.

use wa_api::{Call, GetPage, PageView, Request, SaveBody, TrashPage};
use wa_domain::{Cut, PageId, Timestamp};
use wa_workspace::{MemoryStore, Workspace, demo_page_id};

const DAY_MS: i64 = 86_400_000;
/// Pages, how many days ago the passage was cut, whether its surroundings changed since, and
/// the passage.
const CUTS: [(&str, i64, bool, &str); 5] = [
    (
        "s_pane",
        86,
        false,
        "The catalogue had a drawer for storms. Each card gave the date, the height of the water and the name of whoever had been awake to see it. Iris read a dozen of them standing up, then pulled a stool across and read forty more, and when the bell went for supper she had stopped noticing the cold.",
    ),
    (
        "s_tide",
        85,
        true,
        "Nobody had counted the steps down to the landing stage, or rather everybody had, and no two numbers agreed. The ferryman said sixty-one. The cook, who carried the coal up, said that sixty-one was a young man's number, and that he was welcome to come back and count them again in January with a sack on his shoulder.",
    ),
    (
        "s_harbor",
        12,
        false,
        "Two boys were selling eels out of a bucket and arguing over which of them had caught the larger one. A gull walked between their feet like a landlord. Further along, a woman had hung her washing from the harbour crane, and nobody seemed to mind, least of all the crane, which had not lifted anything since the spring before last.",
    ),
    (
        "s_flats",
        6,
        false,
        "They walked in single file where the sand was ribbed and hard, and kept the church tower behind the left shoulder, as they had been told. Every hundred paces somebody called out the count. It was a way of staying awake, and a way of hearing, from the voice, who was getting tired and would not say so.",
    ),
    (
        "s_arrival",
        0,
        false,
        "The carter had opinions about the road, about the people who had built it, and about the people who had let it go. He gave them in order, with pauses, like a man setting out plates. By the second milestone she knew the price of gravel, the names of three surveyors, and the reason that none of them was welcome at his sister's table.",
    ),
];

/// With `?cuts`, fills the jar. What cannot be done is left out: this is only a picture.
pub fn fill(world: Option<&mut Workspace<MemoryStore>>, now: Timestamp) {
    let Some(world) = world else {
        return;
    };
    let search = crate::start::search();
    let asked = crate::start::pairs(&search).find(|pair| pair.0 == "cuts");
    if let Some((_, how)) = asked {
        let _shown_as_far_as_it_goes = staged(world, now);
        if how == "unreadable" {
            let cuts: Vec<Cut> = world.store().cuts.values().cloned().collect();
            let days = world.store().cut_days.clone();
            world.cuts().open(cuts, days, 2);
        }
    }
    let _counted_anyway = world.cuts().tick(now);
}

/// Goes through the days since the oldest cut, and makes each on its own.
fn staged(world: &mut Workspace<MemoryStore>, now: Timestamp) -> Option<()> {
    let oldest = CUTS.iter().map(|cut| cut.1).max()?;
    for days in (0..=oldest).rev() {
        let at = Timestamp::from_millis(now.millis().saturating_sub(days * DAY_MS));
        world.cuts().tick(at).ok()?;
        for (key, _, moved, passage) in CUTS.iter().filter(|cut| cut.1 == days) {
            make(world, demo_page_id(key), (passage, *moved), at)?;
        }
    }
    let id = demo_page_id("s_flats");
    ask(world, &TrashPage { id }, now).map(|_done| ())
}

/// Writes `passage` into a page after its first paragraph, then takes it out again. With
/// `moved`, it stood between two lines that are gone too.
fn make(
    world: &mut Workspace<MemoryStore>,
    id: PageId,
    (passage, moved): (&str, bool),
    at: Timestamp,
) -> Option<()> {
    let view = ask(world, &GetPage { id }, at)?;
    let body = serde_json::from_value::<PageView>(view).ok()?.page.body;
    let (with, without) = if moved {
        let between = format!("Down.\n\n{passage}\n\nUp.");
        (between, "Down.\n\nUp.".to_owned())
    } else {
        let with = body.split_once("\n\n").map_or_else(
            || format!("{body}\n\n{passage}"),
            |(first, rest)| format!("{first}\n\n{passage}\n\n{rest}"),
        );
        (with, body.clone())
    };
    for (base, next) in [(&body, &with), (&with, &without), (&without, &body)] {
        let call = SaveBody {
            id,
            body: next.clone(),
            base: base.clone(),
        };
        ask(world, &call, at)?;
    }
    Some(())
}

fn ask<C: Call>(
    world: &mut Workspace<MemoryStore>,
    call: &C,
    at: Timestamp,
) -> Option<serde_json::Value> {
    world.handle(&Request::new(call).ok()?, at).ok()
}
