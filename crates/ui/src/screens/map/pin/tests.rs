//! Tests of pin placement and the look of pins.

use wa_api::{PageGone, PinView};
use wa_domain::{Id, PageId};

use super::{Focus, Look, Spot, TIP, anchor, mark, spots};
use crate::view::camera::Camera;

fn pin(x: u16, y: u16, label: &str, gone: Option<PageGone>, conflict: bool) -> PinView {
    PinView {
        id: Id::from_bytes([1; 16]),
        x,
        y,
        label: label.to_owned(),
        page: PageId::from_bytes([2; 16]),
        page_title: "Maren".to_owned(),
        gone,
        conflict,
        of: None,
    }
}

#[test]
fn the_tip_sits_exactly_on_the_point() {
    let (x, y) = anchor((300.0, 200.0));
    assert_eq!((x + TIP.0, y + TIP.1), (300.0, 200.0));
}

#[test]
fn positions_are_fractions_of_the_picture_on_the_stage() {
    let camera = Camera {
        x: 600.0,
        y: 400.0,
        scale: 2.0,
    };
    let found = spots(
        &[pin(5_000, 5_000, "", None, false)],
        camera,
        (1200.0, 800.0),
        (1200.0, 800.0),
    );
    assert_eq!(
        found[0].at,
        (600.0, 400.0),
        "the middle of the picture is the middle of the view"
    );
    assert_eq!(found[0].text, "Maren", "no label: the page's title");
}

#[test]
fn looks_follow_gone_and_conflict() {
    let found = spots(
        &[
            pin(1, 1, "Door", Some(PageGone::NotHere), true),
            pin(1, 1, "Door", None, false),
        ],
        Camera::default(),
        (100.0, 100.0),
        (100.0, 100.0),
    );
    assert!(found[0].look.gone && found[0].look.conflict);
    assert!(!found[1].look.gone && !found[1].look.conflict);
    assert!(found[0].name.contains("Conflict copy"));
}

fn spot(byte: u8) -> Spot {
    Spot {
        id: Id::from_bytes([byte; 16]),
        at: (0.0, 0.0),
        text: String::new(),
        name: String::new(),
        look: Look::default(),
    }
}

#[test]
fn the_open_pin_stands_out_from_its_partner_and_the_moved_pin_wins() {
    let mut found = [spot(1), spot(2), spot(3)];
    let (open, partner, other) = (found[0].id, found[1].id, found[2].id);
    mark(&mut found, Some(open), Some(partner), None);
    let focus: Vec<Focus> = found.iter().map(|s| s.look.focus).collect();
    assert_eq!(focus, [Focus::Open, Focus::Pair, Focus::Plain]);
    mark(&mut found, Some(open), None, Some(other));
    assert_eq!(
        found[0].look.focus,
        Focus::Open,
        "an ordinary open pin is highlighted"
    );
    assert_eq!(found[2].look.focus, Focus::Moving);
}
