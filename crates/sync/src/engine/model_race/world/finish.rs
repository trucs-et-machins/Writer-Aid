//! The end of a racing history: everything lands and settles, and every text is checked.

use super::super::super::model::{DEVICES, Op, settle};
use super::super::tally::Tally;
use super::RaceWorld;
use crate::testkit::{GONE, text};

/// Lets every late write land, settles as the model does, and wants every text that a late
/// write wrote over back on the remote, or rightly replaced.
///
/// The rounds that settle are steps of the race world first: a device can still hold the
/// last copy of a displaced text, such as a purged conflict copy, and only a checked step
/// follows the text there before that copy gives way.
pub(in super::super) fn finish(mut race: RaceWorld) -> Tally {
    race.world.remote.heal();
    let purged = race.world.purged();
    for device in (0..DEVICES).cycle().take(DEVICES * 60) {
        if race.flights.is_empty() {
            break;
        }
        turn(&mut race, device);
    }
    assert!(race.flights.is_empty(), "every write landed");
    for device in (0..DEVICES).cycle().take(DEVICES * 10) {
        turn(&mut race, device);
    }
    settle(&mut race.world);
    let published = race.world.published();
    let lost = race.displaced.lost(&race.world.edits, &published);
    assert!(lost.is_none(), "{lost:?} never came back");
    for path in purged {
        let there = race.world.remote.inner.content(&path).map(text);
        assert!(there.is_some_and(|it| it.starts_with(GONE)), "{path} back");
    }
    race.tally
}

fn turn(race: &mut RaceWorld, device: usize) {
    race.plain(&Op::Sync(device));
    race.plain(&Op::Open(device));
}
