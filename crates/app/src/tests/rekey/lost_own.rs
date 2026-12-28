//! A generation that lost a race brings its own new page and its own purge to the winner, as
//! themselves (ADR 0026, ADR 0031).

use wa_api::{GetPage, PurgePage, StartRekey, TrashPage};
use wa_workspace::demo_page_id;

use super::super::image_purge::map;
use super::super::lineage::PAGE;
use super::super::remote::Cloud;
use super::flow::confirm;
use super::second::{NEWER, start_again};
use super::second_safety::{FIRST, rekeyed_once};
use super::{NEW, relock, sync};

#[test]
fn a_lost_generation_brings_its_own_pages_and_purges_as_themselves() {
    let cloud = Cloud::default();
    let (laptop, phone) = rekeyed_once(&cloud);
    let first = cloud.raw()[FIRST].clone();
    start_again(&phone).unwrap();
    confirm(&phone);
    let kept = cloud.raw()[FIRST].clone();
    cloud.store_raw(FIRST, &first);
    laptop
        .ask(&StartRekey {
            current: NEW.into(),
            new: "the laptop's own synthetic passphrase".into(),
        })
        .unwrap();
    confirm(&laptop);
    let made = map(&laptop, "Made in the losing generation");
    let id = demo_page_id(PAGE);
    laptop.ask(&TrashPage { id }).unwrap();
    laptop.ask(&PurgePage { id, seen: None }).unwrap();
    sync(&laptop, &cloud);
    cloud.store_raw(FIRST, &kept);
    sync(&laptop, &cloud);
    relock(&laptop, NEWER).unwrap();
    for d in [&laptop, &laptop, &laptop, &phone, &laptop, &phone] {
        sync(d, &cloud);
    }
    for d in [&laptop, &phone] {
        assert!(d.ask(&GetPage { id: made }).is_ok(), "as itself");
        assert!(d.ask(&GetPage { id }).is_err(), "still purged");
    }
}
