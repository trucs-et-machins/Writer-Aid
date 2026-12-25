//! Pins in the backup past the saving limit, and pins the switch leaves out.

use serde_json::{Value, json};

use super::backup_pins::{export, import_with_pins, pin_id, pinned_vault};
use super::{fresh, ok};

#[test]
fn a_map_over_the_saving_limit_round_trips_whole() {
    let (mut ws, coast, mira) = pinned_vault();
    let mut reply = export(&mut ws);
    let pins: Vec<Value> = (0..201_u32)
        .map(|n| json!({"id": pin_id(n), "map": coast, "page": mira, "x": 1, "y": 1}))
        .collect();
    for file in reply["files"].as_array_mut().unwrap() {
        if file[0] == "writer-aid-pins.json" {
            file[1] = json!(serde_json::to_string(&json!({"pins": pins})).unwrap());
        }
    }
    let mut other = fresh();
    let first = import_with_pins(&mut other, &reply["files"]);
    assert_eq!(first["pins"], json!(201), "all of them in");
    let again = export(&mut other);
    let before = fresh().state.pins.all().count();
    let mut third = fresh();
    let second = import_with_pins(&mut third, &again["files"]);
    assert_eq!(second["pins"], json!(201 + before), "and out and in again");
    assert_eq!(second["pins_left_out"], json!(0));
}

#[test]
fn pins_left_out_by_the_switch_are_said_to_be() {
    let (mut ws, _coast, _mira) = pinned_vault();
    let reply = export(&mut ws);
    let off = ok(
        &mut ws,
        "import.files",
        json!({"files": reply["files"], "parent": null}),
    );
    assert_eq!(off["pins_off"], json!(true));
    assert_eq!(
        import_with_pins(&mut ws, &reply["files"])["pins_off"],
        json!(false)
    );
}
