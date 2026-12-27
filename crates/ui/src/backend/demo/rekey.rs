//! Demo answers to the passphrase change and re-key calls.
//!
//! `?rekey=copying` starts with a re-key sending its files, `?rekey=stopped` with one cut
//! short, `?rekey=words` and `?rekey=confirm` with the new words waiting, `?rekey=done`
//! after a re-key the old tablet has not followed (`?rekey=remove`: removing the old folder).
//! `?rekey=form` keeps a format 2 vault; `?rekey=again` is a vault re-keyed before, about to be
//! re-keyed again. `?rekey=lost|lost-many` refuse the removal with images lost for good (the
//! confirm with exactly those ids removes it), `?rekey=notcopied` with two still copying;
//! `?rekey=skipped` ends a re-key with two pictures and a page left out;
//! `?rekey=passphrases|keepmine` is a vault two passphrases open.

use serde_json::Value;
use wa_api::{
    ApiError, Call, CancelRekey, ChangePassphrase, ConfirmNewWords, ConfirmRemoveOldVault,
    GetNewWords, GetRekey, KeepOnlyMine, LeftOut, RekeyStatus, RekeyStep, RemoveOldVault, Request,
    ResumeRekey, SessionState, StartRekey, decode_args, encode_reply,
};

use super::Demo;
use super::vault::WORDS;
use lost::{asked, refusal};

mod lost;

/// The files a demo re-key sends.
const TOTAL: u32 = 412;

/// The re-key state the address asks for.
pub fn starting() -> RekeyStatus {
    let search = crate::start::search();
    let asked = crate::start::pairs(&search).find(|(key, _value)| *key == "rekey");
    let value = asked.map_or("", |(_key, value)| value);
    let copying = RekeyStatus {
        step: RekeyStep::Copying,
        done: 147,
        total: TOTAL,
        ..RekeyStatus::default()
    };
    match value {
        "copying" => copying,
        "stopped" => RekeyStatus {
            problem: Some("No connection to Dropbox. Resume when you are back online.".to_owned()),
            ..copying
        },
        "words" | "confirm" => finished(),
        "skipped" => RekeyStatus {
            skipped_images: 2,
            left_out: LeftOut {
                pages: 1,
                pins: 0,
                other: 0,
            },
            ..finished()
        },
        "done" | "remove" | "again" | "lost" | "lost-many" | "notcopied" => RekeyStatus {
            rekeyed: true,
            old_folder: true,
            ..RekeyStatus::default()
        },
        "passphrases" | "keepmine" => RekeyStatus {
            rekeyed: true,
            passphrases: 2,
            ..RekeyStatus::default()
        },
        _ => RekeyStatus::default(),
    }
}

/// Whether the demo world should show the devices after a re-key.
pub fn after() -> bool {
    let search = crate::start::search();
    crate::start::pairs(&search)
        .any(|pair| pair == ("rekey", "done") || pair == ("rekey", "remove"))
}

const fn finished() -> RekeyStatus {
    RekeyStatus {
        step: RekeyStep::Words,
        done: TOTAL,
        total: TOTAL,
        problem: None,
        rekeyed: true,
        old_folder: true,
        skipped_images: 0,
        left_out: LeftOut {
            pages: 0,
            pins: 0,
            other: 0,
        },
        passphrases: 1,
    }
}

/// Answers `request` if it is a re-key call; `None` otherwise.
pub fn answer(demo: &mut Demo, request: &Request) -> Option<Result<Value, ApiError>> {
    if !request.name.starts_with("rekey.") {
        return None;
    }
    if demo.session != SessionState::Unlocked {
        return Some(Err(ApiError::Locked));
    }
    let reply = match request.name.as_str() {
        GetRekey::NAME => encode_reply::<GetRekey>(&demo.rekey),
        ChangePassphrase::NAME => change(demo, request),
        KeepOnlyMine::NAME => keep_only_mine(demo, request),
        StartRekey::NAME => start(demo, request),
        ResumeRekey::NAME => resume(demo, request),
        CancelRekey::NAME => {
            demo.rekey = RekeyStatus::default();
            encode_reply::<CancelRekey>(&demo.rekey)
        },
        GetNewWords::NAME => words(demo).and_then(|w| encode_reply::<GetNewWords>(&w)),
        ConfirmNewWords::NAME => confirm(demo, request),
        RemoveOldVault::NAME => remove_old(demo, None),
        ConfirmRemoveOldVault::NAME => decode_confirm(demo, request),
        _ => Err(ApiError::UnknownCall(request.name.clone())),
    };
    Some(reply)
}

fn change(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<ChangePassphrase>(request)?;
    if call.current.is_empty() {
        return Err(ApiError::BadSecret);
    }
    if !demo.rekey.rekeyed {
        return Err(ApiError::Invalid(
            "this vault needs a re-key before its passphrase can be changed for good".to_owned(),
        ));
    }
    fingerprint_off(demo);
    encode_reply::<ChangePassphrase>(&())
}

fn keep_only_mine(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<KeepOnlyMine>(request)?;
    if call.current.is_empty() {
        return Err(ApiError::BadSecret);
    }
    demo.rekey.passphrases = 1;
    fingerprint_off(demo);
    encode_reply::<KeepOnlyMine>(&demo.rekey)
}

fn start(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<StartRekey>(request)?;
    if call.current.is_empty() {
        return Err(ApiError::BadSecret);
    }
    finish(demo)
}

fn resume(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<ResumeRekey>(request)?;
    if call.new.is_empty() {
        return Err(ApiError::BadSecret);
    }
    finish(demo)
}

fn finish(demo: &mut Demo) -> Result<Value, ApiError> {
    demo.rekey = finished();
    fingerprint_off(demo);
    if let Some(world) = demo.workspace.as_mut() {
        world.devices().demo_rekeyed();
    }
    encode_reply::<StartRekey>(&demo.rekey)
}

fn words(demo: &Demo) -> Result<Vec<String>, ApiError> {
    if demo.rekey.step != RekeyStep::Words {
        return Err(ApiError::Invalid(
            "no new recovery words wait to be confirmed".to_owned(),
        ));
    }
    Ok(WORDS.iter().rev().map(|word| (*word).to_owned()).collect())
}

fn confirm(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<ConfirmNewWords>(request)?;
    let words = words(demo)?;
    let matches = call.words.len() >= 3
        && call.words.iter().all(|(at, typed)| {
            words
                .get(usize::from(*at).wrapping_sub(1))
                .is_some_and(|word| word.eq_ignore_ascii_case(typed.trim()))
        });
    if !matches {
        return Err(ApiError::Invalid(
            "those words do not match. Check your copy of the new words".to_owned(),
        ));
    }
    demo.rekey.step = RekeyStep::Idle;
    encode_reply::<ConfirmNewWords>(&demo.rekey)
}

fn decode_confirm(demo: &mut Demo, request: &Request) -> Result<Value, ApiError> {
    let call = decode_args::<ConfirmRemoveOldVault>(request)?;
    remove_old(demo, Some(&call.acknowledge))
}

fn remove_old(demo: &mut Demo, confirmed: Option<&[String]>) -> Result<Value, ApiError> {
    let behind = demo.workspace.as_mut().and_then(|world| {
        let list = world.devices().list();
        list.devices
            .into_iter()
            .find(|row| row.followed == Some(false))
    });
    let refusing = matches!(asked().as_str(), "lost" | "lost-many" | "notcopied");
    if let Some(row) = behind.filter(|_row| !refusing) {
        return Err(ApiError::Invalid(format!(
            "{} has not unlocked with the new passphrase yet: its late writes could still be in \
             the old folder",
            row.name
        )));
    }
    if let Some(refused) = refusal(confirmed) {
        return Err(ApiError::RemoveOld(refused));
    }
    demo.rekey.old_folder = false;
    encode_reply::<RemoveOldVault>(&demo.rekey)
}

const fn fingerprint_off(demo: &mut Demo) {
    if demo.fingerprint.is_some() {
        demo.fingerprint = Some(false);
    }
}
