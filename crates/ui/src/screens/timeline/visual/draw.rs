//! Drawing the field's pieces: blocks, the lines between a character's scenes, markers,
//! the axis labels, the lane names and the "today in the story" cursor.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, CustomAttribute, ElementChild, Get,
    GlobalAttributes, IntoAny, IntoView, OnAttribute, Set, StyleAttribute, With, WithValue, view,
};

use super::super::memory::Colour;
use super::board::{Board, Open};
use super::input::Hit;
use super::marks::MarkKind;
use super::place::{Item, Rect};
use super::stage::lengths;
use super::ticks::ticks;

/// Room the next month or year label leaves before the first one stays pinned at the start.
const STICKY_ROOM: f64 = 200.0;
/// Shortest block, in pixels along time, that still shows its title.
const TITLED: (f64, f64) = (36.0, 18.0);

/// A box as CSS, time running across or down.
pub fn style(r: Rect, vertical: bool) -> String {
    let (left, top, width, height) = if vertical {
        (r.across, r.along, r.thick, r.length)
    } else {
        (r.along, r.across, r.length, r.thick)
    };
    format!("left:{left:.1}px;top:{top:.1}px;width:{width:.1}px;height:{height:.1}px")
}

/// One item, following the view.
pub fn item(board: Board, item: Item) -> impl IntoView {
    let rect = move || {
        let (span, scroll) = (board.stage.span.get(), board.stage.scroll.get());
        let found = board.lanes.with(|lanes| {
            board
                .model
                .with_value(|m| lanes.rect(m, item, span, scroll))
        });
        found.unwrap_or_default()
    };
    let placed = move || style(rect(), board.stage.vertical.get());
    match item {
        Item::Block(_, n) => block(board, n, rect, placed).into_any(),
        Item::Gap(..) => {
            view! { <div class="wa-vtl__gap" aria-hidden="true" style=placed></div> }.into_any()
        },
        Item::Mark(n) => {
            let (kind, title) = board.model.with_value(|m| {
                m.markers
                    .get(n)
                    .map_or((MarkKind::Born, String::new()), |k| {
                        (k.kind, k.title.clone())
                    })
            });
            let class = format!("wa-vtl__mark wa-vtl__mark--{}", mark_class(kind));
            view! { <div class=class role="img" aria-label=title data-hit=Hit::Mark(n).attribute() style=placed></div> }.into_any()
        },
    }
}

fn block(
    board: Board,
    n: usize,
    rect: impl Fn() -> Rect + Send + Sync + Copy + 'static,
    placed: impl Fn() -> String + Send + Sync + 'static,
) -> impl IntoView {
    let (title, chapter, part) = board.model.with_value(|m| {
        m.blocks
            .get(n)
            .map_or_default(|b| (b.title.clone(), b.chapter, b.part))
    });
    let class = move || {
        let group = match board.colour.get() {
            Colour::Chapter => chapter,
            Colour::Part => part,
        };
        let ink = group.map_or(6, |g| g % 8);
        let room = if board.stage.vertical.get() {
            TITLED.1
        } else {
            TITLED.0
        };
        let bare = if rect().length < room {
            " wa-vtl__block--bare"
        } else {
            ""
        };
        let open = if board.open.get() == Some(Open::Scene(n)) {
            " wa-vtl__block--open"
        } else {
            ""
        };
        let today = if board.model.with_value(|m| m.today) == Some(n) {
            " wa-vtl__block--today"
        } else {
            ""
        };
        format!("wa-vtl__block wa-graph-ink--{ink}{bare}{open}{today}")
    };
    view! {
        <div class=class data-hit=Hit::Scene(n).attribute() style=placed>
            <span class="wa-vtl__title">{title}</span>
        </div>
    }
}

const fn mark_class(kind: MarkKind) -> &'static str {
    match kind {
        MarkKind::Born => "born",
        MarkKind::Died => "died",
        MarkKind::Began => "began",
        MarkKind::Ended => "ended",
        MarkKind::Finding => "finding",
    }
}

/// The axis: the fine labels, and above them the larger unit they belong to.
pub fn axis(board: Board) -> impl IntoView {
    let rows = move || {
        let span = board.stage.span.get();
        let vertical = board.stage.vertical.get();
        let length = lengths(board.stage.size.get(), vertical).0;
        let found = board
            .model
            .with_value(|m| ticks(&m.calendar, span.start, span.day(length), span.per_px));
        let place = |px: f64| {
            if vertical {
                format!("top:{px:.1}px")
            } else {
                format!("left:{px:.1}px")
            }
        };
        let sticky = found
            .major
            .iter()
            .rposition(|t| span.px(t.at) <= 0.0)
            .filter(|i| {
                found
                    .major
                    .get(i + 1)
                    .is_none_or(|next| span.px(next.at) > STICKY_ROOM)
            });
        let major = found.major.iter().enumerate().map(|(i, t)| {
            let px = if Some(i) == sticky {
                0.0
            } else {
                span.px(t.at)
            };
            view! { <span class="wa-vtl__major" style=place(px)>{t.label.clone()}</span> }
        });
        let minor = found.minor.iter().map(|t| {
            view! { <span class="wa-vtl__tick" style=place(span.px(t.at))>{t.label.clone()}</span> }
        });
        view! { {major.collect_view()}{minor.collect_view()} }
    };
    view! { <div class="wa-vtl__axis" aria-hidden="true">{rows}</div> }
}

/// The lane names: "All scenes", then each character, a button opening them beside.
pub fn names(board: Board) -> impl IntoView {
    let heads = move || {
        let (scroll, vertical) = (board.stage.scroll.get(), board.stage.vertical.get());
        board.lanes.with(|lanes| {
            lanes.tops.iter().map(|&(key, top)| {
                let thick = lanes.lane(key).map_or(0.0, |l| l.1);
                let r = Rect { along: 0.0, length: 0.0, across: top - scroll, thick };
                let at = if vertical {
                    format!("left:{:.1}px;width:{:.1}px", r.across, r.thick)
                } else {
                    format!("top:{:.1}px;height:{:.1}px", r.across, r.thick)
                };
                let Some(person) = key else {
                    return view! { <span class="wa-vtl__name wa-vtl__name--all" style=at>"All scenes"</span> }.into_any();
                };
                let title = board.model.with_value(|m| m.people.get(person).map_or_default(|p| p.title.clone()));
                view! {
                    <button type="button" class="wa-vtl__name" style=at title=title
                        on:click=move |_| board.open.set(Some(Open::Person(person)))>{title.clone()}</button>
                }.into_any()
            }).collect_view()
        })
    };
    view! { <div class="wa-vtl__names">{heads}</div> }
}

/// The cursor on the scene being edited, when the timeline was opened from it.
pub fn today(board: Board) -> impl IntoView {
    let start = board.model.with_value(|m| m.today_start());
    start.map(|day| {
        let at = move || {
            let px = board.stage.span.get().px(day);
            if board.stage.vertical.get() {
                format!("top:{px:.1}px")
            } else {
                format!("left:{px:.1}px")
            }
        };
        view! {
            <div class="wa-vtl__today" style=at aria-hidden="true">
                <span class="wa-vtl__today-label">"Today in the story"</span>
            </div>
        }
    })
}

/// A faint band behind each lane, so lanes read as rows (columns on a phone).
pub fn bands(board: Board) -> impl IntoView {
    move || {
        let (scroll, vertical) = (board.stage.scroll.get(), board.stage.vertical.get());
        board.lanes.with(|lanes| {
            let one = |&(key, top): &(Option<usize>, f64)| {
                let thick = lanes.lane(key).map_or(0.0, |l| l.1);
                let at = if vertical {
                    format!("left:{:.1}px;width:{thick:.1}px", top - scroll)
                } else {
                    format!("top:{:.1}px;height:{thick:.1}px", top - scroll)
                };
                view! { <div class="wa-vtl__band" style=at></div> }
            };
            lanes.tops.iter().map(one).collect_view()
        })
    }
}
