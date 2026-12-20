use std::time::{Duration, Instant};

use wa_api::StoryBoard;

use super::{Item, Lanes, Metrics, View, visible};
use crate::screens::timeline::visual::axis::Span;
use crate::screens::timeline::visual::model::Model;
use crate::screens::timeline::visual::model::tests::{at, board, person, scene};

fn view(span: Span) -> View {
    View {
        span,
        length: 1_000.0,
        scroll: 0.0,
        thick: 600.0,
    }
}

#[test]
fn lanes_follow_one_another_and_rows_stack() {
    let model = Model::new(board());
    let lanes = Lanes::new(&[1, 0], Metrics::WIDE);
    assert_eq!(
        lanes.tops[1],
        (Some(1), Metrics::WIDE.all),
        "Bo after All scenes"
    );
    assert!((lanes.total - Metrics::WIDE.all - 80.0).abs() < 1e-9);
    let span = Span::fit(10.0, 15.0, 1_000.0);
    let first = lanes.rect(&model, Item::Block(None, 0), span, 0.0).unwrap();
    let second = lanes.rect(&model, Item::Block(None, 1), span, 0.0).unwrap();
    assert!(second.across > first.across, "the second row is below");
    let scrolled = lanes
        .rect(&model, Item::Block(None, 0), span, 30.0)
        .unwrap();
    assert!(
        (first.across - scrolled.across - 30.0).abs() < 1e-9,
        "lanes scroll"
    );
    let phone = Lanes::new(&[0], Metrics::columns(300.0, 2));
    let wide = phone.rect(&model, Item::Block(None, 0), span, 0.0).unwrap();
    let inset = phone.rect(&model, Item::Block(None, 1), span, 0.0).unwrap();
    assert!(
        inset.across > wide.across && inset.thick < wide.thick,
        "rows step in on phones"
    );
}

#[test]
fn only_what_is_on_screen_is_drawn() {
    let model = Model::new(board());
    let lanes = Lanes::new(&[0, 1], Metrics::WIDE);
    let all = visible(&model, &lanes, view(Span::fit(10.0, 15.0, 1_000.0)));
    assert!(all.contains(&Item::Block(None, 2)) && all.contains(&Item::Block(Some(1), 1)));
    assert!(all.contains(&Item::Gap(0, 0, 2)), "Ada is away on day 11");
    assert!(
        !all.contains(&Item::Gap(0, 1, 2)),
        "the line starts where she was last"
    );
    let early = visible(&model, &lanes, view(Span::fit(-40.0, -20.0, 1_000.0)));
    assert_eq!(early.len(), 1, "only Ada's birth: {early:?}");
    let mut low = view(Span::fit(10.0, 15.0, 1_000.0));
    low.scroll = 500.0;
    assert!(
        visible(&model, &lanes, low).is_empty(),
        "lanes scrolled away"
    );
}

#[test]
fn five_hundred_scenes_and_forty_characters_stay_quick() {
    let started = Instant::now();
    let mut big = StoryBoard {
        characters: (0..40)
            .map(|n| person(n, &format!("P{n}"), Some(at(-9_000, ""))))
            .collect(),
        ..StoryBoard::default()
    };
    big.scenes = (0..500_u32)
        .map(|n| {
            let day = i64::from(n) * 3;
            let who = vec![n % 40, (n * 7 + 3) % 40, (n * 13 + 5) % 40];
            scene(
                u8::try_from(n % 250).unwrap(),
                at(day, ["", "dawn", "18:30"][usize::try_from(n % 3).unwrap()]),
                who,
            )
        })
        .collect();
    let model = Model::new(big);
    let people: Vec<usize> = (0..40).collect();
    let lanes = Lanes::new(&people, Metrics::WIDE);
    let (first, last) = model.extent().unwrap();
    let mut drawn = 0;
    for step in 0..60 {
        let span = Span::fit(first, last, 1_000.0).zoom(1.1_f64.powi(step), 500.0);
        let mut seen = view(span);
        seen.thick = 2_000.0;
        drawn = visible(&model, &lanes, seen).len();
    }
    let took = started.elapsed();
    println!("500 scenes, 40 lanes, 60 frames: {took:?}");
    assert!(
        model.people.iter().all(|p| !p.blocks.is_empty()),
        "every lane has scenes"
    );
    assert!(drawn > 0, "something on screen");
    assert!(took < Duration::from_secs(5), "{took:?}");
}
