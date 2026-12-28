//! The days a scene offers.

use wa_domain::{StoryDate, StoryMoment};

use super::{each_day, only_day};

#[test]
fn a_scene_over_days_lists_each_and_chooses_none() {
    let mut date = StoryDate::on(4);
    date.start.time = "dusk".to_owned();
    assert_eq!(only_day(&date), Some(date.start.clone()));
    date.end = Some(StoryMoment::on(6));
    assert_eq!(only_day(&date), None);
    let days = each_day(&date).unwrap();
    assert_eq!(days[0], date.start, "the first day keeps the time");
    assert_eq!(days[1..], [StoryMoment::on(5), StoryMoment::on(6)]);
    date.end = Some(StoryMoment::on(4_000));
    assert_eq!(each_day(&date), None, "too many to list");
}
