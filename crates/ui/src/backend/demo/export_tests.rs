use leptos::prelude::{GetUntracked, RwSignal};
use wa_api::{
    ApiError, Call, ExportBackup, ExportCheck, ExportToFolder, RekeyStatus, RemoteKind, Request,
    SessionState, Settings,
};
use wa_domain::{ExportScope, Timestamp};
use wa_workspace::{MemoryStore, Workspace, demo_page_id};

use super::super::Demo;
use super::super::device::{answer, idle};
use super::counted;
use crate::screens::settings::backup::gate::{Export, Write};
use crate::screens::settings::backup::waiting::Waiting;

const NOW: Timestamp = Timestamp::from_millis(1_750_000_000_000);

fn world() -> Workspace<MemoryStore> {
    Workspace::demo(MemoryStore::default(), NOW).expect("the demo world")
}

fn ask<C: Call>(world: &mut Workspace<MemoryStore>, call: &C) -> C::Reply {
    let request = Request::new(call).expect("request");
    let reply = world.handle(&request, NOW).expect("reply");
    serde_json::from_value(reply).expect("shape")
}

fn send(world: &mut Workspace<MemoryStore>, write: Write) -> Result<u32, ApiError> {
    let request = Request::new(&write.call())?;
    counted(world, &request, NOW).map(|reply| serde_json::from_value(reply).expect("a count"))
}

fn waiting() -> Waiting {
    Waiting {
        export: RwSignal::new(Export::default()),
        open: RwSignal::new(false),
    }
}

/// The dialog's steps for `scope`: check, the question if one comes, its yes, the write.
fn exported(world: &mut Workspace<MemoryStore>, scope: &ExportScope) -> (bool, u32) {
    let check = ask(
        world,
        &ExportCheck {
            scope: scope.clone(),
        },
    );
    let gate = waiting();
    let at_once = gate
        .answered("~/backup".to_owned(), scope.clone(), Ok(check))
        .expect("checked");
    let asked = gate.open.get_untracked();
    let write = at_once.or_else(|| gate.yes()).expect("a write");
    (asked, send(world, write).expect("written"))
}

fn real_count(world: &mut Workspace<MemoryStore>, scope: ExportScope) -> usize {
    ask(world, &ExportBackup { scope }).files.len()
}

#[test]
fn the_whole_vault_asks_first_and_counts_the_real_backup() {
    let mut world = world();
    let (asked, files) = exported(&mut world, &ExportScope::Vault);
    assert!(asked, "the demo's map pictures are left out");
    let real = real_count(&mut world, ExportScope::Vault);
    assert_eq!(usize::try_from(files), Ok(real));
}

#[test]
fn a_part_without_maps_is_written_at_once() {
    let mut world = world();
    let scope = ExportScope::Subtree {
        root: demo_page_id("ch1"),
    };
    let (asked, files) = exported(&mut world, &scope);
    assert!(!asked, "nothing is left out");
    assert_eq!(usize::try_from(files), Ok(real_count(&mut world, scope)));
}

#[test]
fn a_path_the_app_would_refuse_is_an_error() {
    let mut world = world();
    let write = |path: &str| Write {
        path: path.to_owned(),
        scope: ExportScope::Vault,
        pins: 0,
    };
    for path in ["", "  ", "backup", "~other/backup"] {
        let refused = send(&mut world, write(path));
        assert!(matches!(refused, Err(ApiError::Invalid(_))), "{path:?}");
    }
    for path in ["/tmp/backup", "~", " ~/backup ", "C:\\backup"] {
        assert!(send(&mut world, write(path)).is_ok(), "{path:?}");
    }
}

/// A demo host as the tab holds it, without reading the address bar.
fn host(session: SessionState) -> Demo {
    Demo {
        workspace: Some(world()),
        session,
        settings: Settings::default(),
        sync: idle(RemoteKind::None, None),
        empty_remote: false,
        pending: None,
        nextcloud: None,
        fingerprint: None,
        phone: super::super::phone_folder::Phone::starting(None),
        rekey: RekeyStatus::default(),
        sealed: Vec::new(),
        unreadable: 0,
    }
}

#[test]
fn the_host_answers_the_export_only_while_unlocked() {
    let request = Request::new(&ExportToFolder {
        path: "~/backup".to_owned(),
        scope: ExportScope::Vault,
    })
    .expect("request");
    let reply = answer(&mut host(SessionState::Unlocked), &request, NOW);
    assert!(matches!(reply, Some(Ok(_))), "answered, not Unsupported");
    let locked = answer(&mut host(SessionState::Locked), &request, NOW);
    assert!(matches!(locked, Some(Err(ApiError::Locked))));
}
