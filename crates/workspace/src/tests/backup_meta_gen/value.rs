//! Random sheet values, links by index.

use proptest::prelude::{Strategy, any};
use proptest::{collection, prop_oneof};
use wa_domain::{FieldValue, PageId};

#[derive(Clone, Debug)]
pub(super) enum Val {
    Text(String),
    Number(i64),
    Choice(String),
    Link(usize),
    Links(Vec<usize>),
}

pub(super) fn val() -> impl Strategy<Value = Val> {
    prop_oneof![
        "(?s).{0,8}".prop_map(Val::Text),
        any::<i64>().prop_map(Val::Number),
        ".{0,6}".prop_map(Val::Choice),
        any::<usize>().prop_map(Val::Link),
        collection::vec(any::<usize>(), 0..3).prop_map(Val::Links),
    ]
}

/// The value `val` stands for, links among `ids`.
pub(super) fn value(val: &Val, ids: &[PageId]) -> FieldValue {
    let pick = |n: &usize| ids[n % ids.len()];
    match val {
        Val::Text(text) => FieldValue::Text(text.clone()),
        Val::Number(number) => FieldValue::Number(*number),
        Val::Choice(text) => FieldValue::Choice(text.clone()),
        Val::Link(to) => FieldValue::Link(pick(to)),
        Val::Links(to) => FieldValue::Links(to.iter().map(pick).collect()),
    }
}
