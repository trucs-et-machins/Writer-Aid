//! Property test: racing writers on a server that checks a condition first and writes later.
//!
//! This is [`model`](super::model) with every put read back, as the WebDAV remote does
//! (ADR 0041), and with rounds in which a write is **late**: other devices act and sync
//! between its check and its landing, which can be several rounds away, whatever its sender
//! was told. The server keeps the old file or the new one, never half of one.
//!
//! Every rule of the model holds at every moment. Only a text that a late write wrote over
//! may be missing on the remote, only while a device holds it, and it is back in the end,
//! unless a writer replaced it or purged the copy that held it.
//! With `vault.json` of format 3 no race costs a passphrase, not even one of two changed at
//! once. In format 2 it can, so there it does not race: `limits.rs` shows what is lost.

mod devices;
mod displaced;
mod half_written;
mod limits;
mod regressions;
mod server;
mod tally;
mod world;

use proptest::prelude::*;
use proptest::test_runner::{RngAlgorithm, TestError, TestRng, TestRunner};

use self::devices::Headers;
use self::server::{Fate, Lands, Reply};
use self::tally::Tally;
use self::world::{RaceWorld, finish};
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
    finish(world)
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
