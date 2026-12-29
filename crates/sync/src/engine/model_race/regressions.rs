//! Histories that once failed the property test, which keeps no failure file.

use super::super::model::Op;
use super::devices::Headers;
use super::server::{Fate, Lands, Reply};
use super::{Step, run};

fn fate(during: &[Op], lands: Lands, after: &[Op]) -> Fate {
    Fate {
        during: during.to_vec(),
        lands,
        after: after.to_vec(),
        reply: Reply::Answered,
    }
}

/// A late write lands on a page only device 2 had sent, so device 2 keeps its text as a
/// conflict copy. Its writer purges that copy while the others still hold it. That is the
/// writer's choice, so the text need not come back.
#[test]
fn a_purged_copy_of_a_displaced_text_stays_purged() {
    let later = Lands::AfterOthers;
    let steps = [
        Step::Race(
            vec![Op::Passphrase(0)],
            0,
            vec![fate(&[], later, &[Op::Write(2, 1)])],
        ),
        Step::Plain(Op::Shadow(1)),
        Step::Plain(Op::Sync(0)),
        Step::Race(vec![], 0, vec![fate(&[], Lands::AfterCalls(8), &[])]),
        Step::Plain(Op::Locked(2)),
        Step::Plain(Op::Sync(2)),
        Step::Race(
            vec![Op::Write(0, 0)],
            0,
            vec![
                fate(&[Op::Sync(2), Op::Sync(2)], later, &[]),
                fate(&[], later, &[Op::PurgeCopy(2, 0)]),
                fate(&[Op::Sync(1)], later, &[]),
            ],
        ),
    ];
    let tally = run(&steps, Headers::Format3, true);
    assert_eq!(tally.blind, 1, "one text was written over");
}

/// Two devices write a page over the same version, and the server accepts both. The writes
/// land one right after the other, so the second wipes a text it never saw. The device
/// that wrote it was told of a conflict, keeps it, and sends it again as a copy.
#[test]
fn two_writes_accepted_for_one_version_can_land_together() {
    let steps = [
        Step::Plain(Op::Write(0, 0)),
        Step::Plain(Op::Sync(0)),
        Step::Plain(Op::Sync(1)),
        Step::Race(
            vec![Op::Write(0, 0), Op::Write(1, 0)],
            0,
            vec![
                fate(&[Op::Sync(1)], Lands::AfterCalls(4), &[]),
                fate(&[], Lands::AfterCalls(0), &[]),
            ],
        ),
    ];
    let tally = run(&steps, Headers::Format3, true);
    assert_eq!(tally.blind, 1, "one text was written over");
}
