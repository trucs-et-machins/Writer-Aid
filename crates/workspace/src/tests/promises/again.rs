//! What survives trouble with files: a file damaged while the vault was open is written again
//! from memory, and the darlings jar goes on counting its days after an unlock.

use serde_json::json;
use wa_domain::{DeviceId, DeviceState};

use crate::tests::cuts::{page, scene};
use crate::tests::{DAY, NOW, at, fresh, me, ok, pid, reopened, write};

#[test]
fn a_damaged_file_is_written_again_from_memory_and_only_if_it_is_held() {
    let mut ws = fresh();
    ws.devices().write_state(NOW).unwrap();
    let page = ws.state.pages[&pid(&ws, "Scene 1")].clone();
    ws.store_mut().pages.remove(&page.id);
    ws.store_mut().devices.clear();
    let written = ws.write_again("pages", *page.id.as_bytes());
    assert_eq!(written, Ok(true));
    assert_eq!(ws.store().pages[&page.id], page, "whole again");
    assert_eq!(ws.write_again("devices", *me().as_bytes()), Ok(true));
    assert!(ws.store().devices.contains_key(&me()));
    let phone = DeviceId::from_bytes([8; 16]);
    ws.apply_device(DeviceState::new(phone, "Phone".to_owned()));
    let writes = ws.store().writes;
    for (folder, id) in [
        ("pages", [3; 16]),
        ("nowhere", *page.id.as_bytes()),
        ("devices", *phone.as_bytes()),
    ] {
        assert_eq!(ws.write_again(folder, id), Ok(false), "{folder}");
    }
    assert_eq!(ws.store().writes, writes, "nothing written");
}

#[test]
fn a_cut_has_as_many_days_left_after_an_unlock_as_before_it() {
    let (mut ws, id, [a, b, c]) = scene();
    write(&mut ws, &id, &page(&[&a, &b, &c]));
    write(&mut ws, &id, &page(&[&a, &c]));
    ws.cuts().tick(at(DAY)).unwrap();
    let cuts = ws.store().cuts.values().cloned().collect();
    let days = ws.store().cut_days.clone();
    let mut later = reopened(&ws);
    later.cuts().open(cuts, days, 0);
    later.cuts().tick(at(DAY + 1)).unwrap();
    for world in [&mut ws, &mut later] {
        let list = ok(world, "cut.list", json!(null));
        assert_eq!(list["cuts"][0]["days_left"], 89);
    }
}
