//! Facts by story date (ADR 0038) after a passphrase change.

use wa_api::SyncNow;

use super::super::facts::{blue_then_grey, form, named};
use super::super::remote::Cloud;
use super::flow::{confirm, start, three};
use super::{NEW, relock, sync};

#[test]
fn a_history_follows_a_passphrase_change() {
    let cloud = Cloud::default();
    let (laptop, phone, tablet) = three(&cloud);
    let (who, title) = blue_then_grey(&laptop);
    for device in [&laptop, &phone, &tablet] {
        sync(device, &cloud);
    }
    let before = form(&laptop, who);
    start(&laptop).unwrap();
    confirm(&laptop);
    phone.ask(&SyncNow).unwrap();
    relock(&phone, NEW).unwrap();
    sync(&phone, &cloud);
    for device in [&laptop, &phone] {
        assert_eq!(form(device, who), before);
        assert_eq!(named(device, &title).len(), 1, "as itself, no copy");
    }
}
