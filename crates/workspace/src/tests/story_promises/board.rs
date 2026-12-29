//! The board draws only relationships it can place: live, dated, between two pages, and
//! touching a character in a dated scene.

use serde_json::{Value, json};
use wa_domain::{Extra, PageId, Relation, RelationId, RelationRecord};

use crate::tests::facts::date;
use crate::tests::{NOW, Ws, create, fresh, id_of, ok, write};

type Days = (Option<i64>, Option<i64>);

/// A relationship as sync would bring it in.
fn arrived(ws: &mut Ws, label: &str, ends: [&Value; 2], (start, end): Days, conflict: bool) {
    let [from, to] = ends.map(|id| serde_json::from_value::<PageId>(id.clone()).unwrap());
    let nth = u8::try_from(ws.state.relations.len()).unwrap();
    let relation = Relation {
        id: RelationId::from_bytes([nth; 16]),
        from,
        to,
        label: label.to_owned(),
        back: "back".to_owned(),
        note: String::new(),
        start,
        end,
        conflict,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    ws.relations()
        .apply(RelationRecord::Live(Box::new(relation)));
}

#[test]
fn only_live_dated_relationships_of_someone_on_the_board_are_drawn() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Ada and Bo wait.");
    date(&mut ws, &scene, 10, 10);
    let [ada, bo, cy, di, gone] =
        ["Ada", "Bo", "Cy", "Di", "Gone"].map(|it| create(&mut ws, "character", it, &Value::Null));
    ok(&mut ws, "page.trash", json!({"id": gone}));
    let from = (Some(1), None);
    arrived(&mut ws, "starts", [&ada, &bo], from, false);
    arrived(&mut ws, "ends", [&ada, &cy], (None, Some(9)), false);
    arrived(&mut ws, "other way", [&cy, &bo], from, false);
    arrived(&mut ws, "lost version", [&ada, &bo], from, true);
    arrived(&mut ws, "no days", [&ada, &bo], (None, None), false);
    arrived(&mut ws, "to the trash", [&ada, &gone], from, false);
    arrived(&mut ws, "from the trash", [&gone, &ada], from, false);
    arrived(&mut ws, "to herself", [&ada, &ada], from, false);
    arrived(&mut ws, "nobody on the board", [&cy, &di], from, false);
    let board = ok(&mut ws, "timeline.board", Value::Null);
    let mut drawn: Vec<[&str; 3]> = board["relations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|it| ["label", "from_title", "to_title"].map(|key| it[key].as_str().unwrap()))
        .collect();
    drawn.sort_unstable();
    let expected = [
        ["ends", "Ada", "Cy"],
        ["other way", "Cy", "Bo"],
        ["starts", "Ada", "Bo"],
    ];
    assert_eq!(drawn, expected);
}
