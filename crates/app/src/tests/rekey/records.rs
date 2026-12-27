//! Relationships and marks a follower brings across show in the same sync round, like pins, and
//! under their own ids (WB-69).

use wa_api::{ListMarks, SyncNow};

use super::super::join::save;
use super::super::marks::{self, add, notes};
use super::super::relations::{mentor, relabel};
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::{NEW, relock, sync};

#[test]
fn a_relationship_and_a_mark_made_offline_show_in_the_round_that_brings_them() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    save(&laptop, marks::PAGE, marks::TEXT);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    cloud.cut_after(0);
    let row = mentor(&phone);
    relabel(&phone, &row, "Changed offline");
    let mark = add(&phone, "Nobody came");
    cloud.heal();
    start(&laptop).unwrap();
    confirm(&laptop);
    phone.ask(&SyncNow).unwrap();
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    assert_eq!(notes(&phone), ["First note."], "the mark shows at once");
    let rows = phone.ask(&ListMarks).unwrap();
    assert!(rows.iter().any(|it| it.id == mark), "as itself, no copy");
    let shown = super::super::relations::labels(&phone);
    assert!(
        shown.iter().any(|label| label == "Changed offline"),
        "the relationship shows at once: {shown:?}"
    );
}
