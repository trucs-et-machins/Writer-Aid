//! What v0.5.2 makes of setups and payoffs (ADR 0025). Its mark types are frozen below,
//! copied from `crates/domain/src/mark.rs` at tag `v0.5.2`, and read through `load::parse`,
//! which that tag shares with this one. A record it cannot write back whole is `Newer`:
//! never shown, never written over, carried by sync as opaque bytes (ADR 0014).

use wa_domain::{Id, MarkKind, MarkRecord};
use wa_vault::{ObjectKind, SecretString, Vault};

use super::{expected, write_local};
use crate::load;

/// The stored mark types of v0.5.2, as they were.
mod v052 {
    use serde::{Deserialize, Serialize};
    use wa_domain::{Anchor, Extra, MarkId, PageId, Timestamp};

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub(super) enum MarkKind {
        Fix,
        Cut,
        Check,
        Idea,
        Good,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub(super) struct Mark {
        pub(super) id: MarkId,
        pub(super) page: PageId,
        pub(super) kind: MarkKind,
        #[serde(default)]
        pub(super) note: String,
        pub(super) anchor: Anchor,
        pub(super) created: Timestamp,
        pub(super) updated: Timestamp,
        #[serde(default)]
        pub(super) done: Option<Timestamp>,
        #[serde(default, skip_serializing_if = "core::ops::Not::not")]
        pub(super) conflict: bool,
        #[serde(flatten)]
        pub(super) extra: Extra,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    pub(super) struct MarkTombstone {
        pub(super) id: MarkId,
        pub(super) page: PageId,
        pub(super) deleted: Timestamp,
        #[serde(flatten)]
        pub(super) extra: Extra,
    }

    #[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(tag = "state", rename_all = "snake_case")]
    pub(super) enum MarkRecord {
        Live(Box<Mark>),
        Gone(Box<MarkTombstone>),
    }
}

#[test]
fn v052_leaves_setups_and_payoffs_alone_and_keeps_reading_every_other_mark() {
    let name = "format-2-g";
    let scratch = tempfile::tempdir().unwrap();
    write_local(name, scratch.path());
    let passphrase = expected(name).test_only_passphrases[0].clone();
    let vault = Vault::unlock(scratch.path(), &SecretString::from(passphrase)).unwrap();
    let (mut refused, mut read) = (0, 0);
    for raw in vault.list(ObjectKind::Mark).unwrap() {
        let plain = vault
            .read(ObjectKind::Mark, &Id::<()>::from_bytes(raw))
            .unwrap();
        let plain = plain.unwrap();
        let old = load::parse::<v052::MarkRecord>(&plain);
        let (now, _) = load::parse::<MarkRecord>(&plain).unwrap();
        let story = match &now {
            MarkRecord::Live(mark) => mark.kind.is_story(),
            MarkRecord::Gone(_) => false,
        };
        if story {
            assert!(
                old.is_none(),
                "v0.5.2 cannot write it back whole: it never changes it"
            );
            refused += 1;
        } else {
            let (old, _) = old.unwrap();
            assert_eq!(
                serde_json::to_value(old).unwrap(),
                serde_json::to_value(&now).unwrap()
            );
            read += 1;
        }
    }
    assert_eq!(
        (refused, read),
        (4, 5),
        "two setups and two payoffs; the rest as before"
    );
    let kinds = MarkKind::ALL.map(|kind| serde_json::to_value(kind).unwrap());
    let old = [
        v052::MarkKind::Fix,
        v052::MarkKind::Cut,
        v052::MarkKind::Check,
        v052::MarkKind::Idea,
        v052::MarkKind::Good,
    ];
    assert_eq!(
        kinds,
        old.map(|kind| serde_json::to_value(kind).unwrap()),
        "names kept"
    );
}
