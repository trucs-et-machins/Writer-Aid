//! Property test: racing writers on a server that checks a condition first and writes later.
//!
//! This is [`model`](super::model) with every put read back, as the WebDAV remote does
//! (ADR 0041), and with rounds in which a write is **late**: other devices act and sync
//! between its check and its landing, which can be several rounds away, whatever its sender
//! was told. The server keeps the old file or the new one, never half of one.
//!
//! Every rule of the model holds at every moment. Only a text that a late write wrote over
//! may be missing on the remote, only while a device holds it, and it is back in the end.
//! With `vault.json` of format 3 no race costs a passphrase, not even one of two changed at
//! once. In format 2 it can, so there it does not race: `limits.rs` shows what is lost.

mod devices;
mod displaced;
mod half_written;
mod limits;
mod server;
mod tally;
mod world;

use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, TestError, TestRng, TestRunner};

use self::devices::Headers;
use self::server::{Fate, Lands, Reply};
use self::tally::Tally;
use self::world::RaceWorld;
use super::model::{DEVICES, Op, SLOTS, cases, op};

/// One step of a racing history.
#[derive(Debug, Clone)]
enum Step {
    /// Any operation of the model. Late writes under way go on landing.
    Plain(Op),
    /// Edits, then a round of a device whose next puts meet these fates.
    Race(Vec<Op>, usize, Vec<Fate>),
}

/// What a writer or another device can do while a put is under way.
fn act() -> impl Strategy<Value = Op> {
    let device = || 0..DEVICES;
    let at = || (0..DEVICES, 0..SLOTS);
    prop_oneof![
        8 => device().prop_map(Op::Sync),
        4 => at().prop_map(|(a, b)| Op::Write(a, b)),
        1 => (at(), any::<bool>()).prop_map(|((a, b), c)| Op::BadStamp(a, b, c)),
        1 => at().prop_map(|(a, b)| Op::Purge(a, b)),
        1 => at().prop_map(|(a, b)| Op::EditCopy(a, b)),
        1 => at().prop_map(|(a, b)| Op::PurgeCopy(a, b)),
        2 => device().prop_map(Op::Passphrase),
    ]
}

fn fate() -> impl Strategy<Value = Fate> {
    let lands = prop_oneof![
        3 => Just(Lands::AfterOthers),
        3 => (0..12_usize).prop_map(Lands::AfterCalls),
        2 => (12..60_usize).prop_map(Lands::AfterCalls),
    ];
    let reply = prop_oneof![
        6 => Just(Reply::Answered),
        1 => Just(Reply::Cut),
        1 => Just(Reply::ReadBackFails),
    ];
    let acts = |most| prop::collection::vec(act(), 0..most);
    (acts(5), lands, acts(2), reply).prop_map(|(during, lands, after, reply)| Fate {
        during,
        lands,
        after,
        reply,
    })
}

fn step() -> impl Strategy<Value = Step> {
    let device = || 0..DEVICES;
    let edits = prop_oneof![
        3 => (device(), device(), 0..SLOTS)
            .prop_map(|(a, b, slot)| vec![Op::Write(a, slot), Op::Write(b, slot)]),
        1 => (device(), device()).prop_map(|(a, b)| vec![Op::Passphrase(a), Op::Passphrase(b)]),
        2 => prop::collection::vec(act(), 0..3),
    ];
    let fates = prop::collection::vec(fate(), 1..5);
    prop_oneof![
        3 => op().prop_map(Step::Plain),
        2 => (edits, device(), fates).prop_map(|(a, b, c)| Step::Race(a, b, c)),
    ]
}

fn history() -> impl Strategy<Value = (Vec<Step>, Headers)> {
    let headers = prop_oneof![1 => Just(Headers::Format2), 4 => Just(Headers::Format3)];
    (prop::collection::vec(step(), 1..30), headers)
}

fn run(steps: &[Step], headers: Headers, read_back: bool) -> Tally {
    let mut world = RaceWorld::new(read_back, headers);
    for step in steps {
        match step {
            Step::Plain(op) => world.plain(op),
            Step::Race(edits, device, fates) => world.race(edits, *device, fates),
        }
    }
    world.finish()
}

#[test]
fn racing_writers_never_lose_a_text() {
    let total = std::cell::RefCell::new(Tally::default());
    let config = ProptestConfig {
        failure_persistence: None,
        ..cases(64)
    };
    let wanted = config.cases;
    let result = TestRunner::new(config).run(&history(), |(steps, headers)| {
        total.borrow_mut().add(&run(&steps, headers, true));
        Ok(())
    });
    let total = total.into_inner();
    println!("{wanted} histories: {total:?}");
    if let Err(err) = result {
        panic!("{err}");
    }
}

#[test]
fn without_the_read_back_the_same_test_fails() {
    let config = ProptestConfig {
        failure_persistence: None,
        max_shrink_iters: 0,
        ..ProptestConfig::with_cases(400)
    };
    let rng = TestRng::deterministic_rng(RngAlgorithm::ChaCha);
    let result = TestRunner::new_with_rng(config, rng).run(&history(), |(steps, headers)| {
        run(&steps, headers, false);
        Ok(())
    });
    assert!(matches!(result, Err(TestError::Fail(..))), "{result:?}");
}

/// A copy of a displaced text reaches another device, then its writer purges it here. The
/// last copy leaves the other device only while everything settles: that is no loss.
#[test]
fn a_purged_copy_of_a_displaced_text_need_not_come_back() {
    let meets = |during: Vec<Op>, lands, after: Vec<Op>| Fate {
        during,
        lands,
        after,
        reply: Reply::Answered,
    };
    let (soon, late) = (Lands::AfterOthers, Lands::AfterCalls(12));
    let steps = [
        Step::Plain(Op::Write(2, 1)),
        Step::Plain(Op::Shadow(1)),
        Step::Plain(Op::Sync(0)),
        Step::Race(
            vec![Op::Passphrase(0)],
            0,
            vec![meets(vec![], late, vec![])],
        ),
        Step::Plain(Op::Locked(2)),
        Step::Plain(Op::Sync(2)),
        Step::Race(
            vec![Op::Write(0, 0)],
            0,
            vec![
                meets(vec![Op::Sync(2), Op::Sync(2)], soon, vec![]),
                meets(vec![], soon, vec![Op::PurgeCopy(2, 0)]),
                meets(vec![Op::Sync(1)], soon, vec![]),
            ],
        ),
    ];
    let tally = run(&steps, Headers::Format3, true);
    assert_eq!(tally.blind, 1, "one text was written over");
}

/// Two late writes land one right after the other: the second writes over the first.
#[test]
fn a_late_write_may_land_on_another_late_write() {
    let meets = |during: Vec<Op>, lands| Fate {
        during,
        lands,
        after: vec![],
        reply: Reply::Answered,
    };
    let edits = vec![Op::Write(1, 0), Op::Write(0, 0)];
    let shared = [Op::Write(0, 0), Op::Sync(0), Op::Sync(1)].map(Step::Plain);
    for calls in 0..6 {
        for more in 0..6 {
            let fates = vec![
                meets(vec![Op::Sync(0)], Lands::AfterCalls(calls)),
                meets(vec![], Lands::AfterCalls(more)),
            ];
            let race = Step::Race(edits.clone(), 1, fates);
            let steps = [&shared[..], &[race]].concat();
            run(&steps, Headers::Format3, true);
        }
    }
}
