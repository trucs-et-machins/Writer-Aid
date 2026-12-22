//! The card of the dot pointed at (hover, long press or keyboard), and the words of the line
//! the mouse rests on. Both float over the stage, kept inside it.

use std::time::Duration;

use leptos::prelude::{
    ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, GlobalAttributes,
    IntoView, Memo, StyleAttribute, Track, With, WithValue, component, set_timeout, view,
};
use wa_domain::PageId;

use super::scene::Scene;
use super::select::Selection;
use super::stage::{Stage, phone};
use super::ties::{line_text, roles};
use crate::screens::page::text::{kind_name, shown_title};
use crate::screens::search::kit::count;
use crate::state::use_app;
use crate::view::camera::Point;

/// How long the pointer rests before the page is read for its card.
const READ_AFTER: Duration = Duration::from_millis(160);
/// The card's size in pixels, to keep it on the stage.
const CARD: Point = (288.0, 176.0);

/// Where the card goes for a dot at `dot` on a `stage`: below right of it, flipped to stay
/// inside; on a phone, across the top or the bottom, away from the dot.
pub fn place(dot: Point, stage: Point, compact: bool) -> Point {
    let gap = 18.0;
    if compact {
        let top = if dot.1 > stage.1 / 2.0 {
            8.0
        } else {
            stage.1 - CARD.1 - 8.0
        };
        return (8.0, top.max(8.0));
    }
    let left = if dot.0 + gap + CARD.0 > stage.0 {
        dot.0 - gap - CARD.0
    } else {
        dot.0 + gap
    };
    let top = if dot.1 + gap + CARD.1 > stage.1 {
        dot.1 - gap - CARD.1
    } else {
        dot.1 + gap
    };
    (left.max(8.0), top.max(8.0))
}

/// The card of the page pointed at.
#[component]
pub fn Card(
    /// The stage.
    at: Stage,
    /// The screen's shared state.
    scene: Scene,
) -> impl IntoView {
    let app = use_app();
    let shown = Memo::new(move |_| {
        let id = scene.pick.with(Selection::card)?;
        Some((id, at.index(id)?))
    });
    Effect::new(move |_| {
        if let Some((id, _)) = shown.get() {
            let still = move || shown.get_untracked().map(|s| s.0) == Some(id);
            set_timeout(
                move || {
                    if still() {
                        scene.want(app, id);
                    }
                },
                READ_AFTER,
            );
        }
    });
    move || shown.get().map(|(id, n)| body(at, scene, id, n))
}

/// The card itself.
fn body(at: Stage, scene: Scene, id: PageId, index: usize) -> impl IntoView {
    let node = at.nodes.with_value(|nodes| nodes.get(index).cloned());
    let (title, kind, degree, x, y) = node.map_or_else(
        || (String::new(), String::new(), 0, 0.0, 0.0),
        |d| {
            (
                shown_title(&d.title),
                kind_name(d.kind.as_str()),
                d.degree,
                d.x,
                d.y,
            )
        },
    );
    let compact = move || {
        at.size.track();
        phone()
    };
    let style = move || {
        let size = at.size.get();
        let (left, top) = place(at.camera.get().to_screen(x, y, size), size, compact());
        format!("left: {left:.0}px; top: {top:.0}px")
    };
    let preview = move || scene.previews.with(|all| all.get(&id).cloned());
    let summary = move || preview().map(|p| p.summary).filter(|s| !s.is_empty());
    let kind = move || preview().map_or_else(|| kind.clone(), |p| p.kind);
    let facts = move || {
        let links = count(usize::try_from(degree).unwrap_or(0), "link", "links");
        let words =
            preview().map(|p| count(usize::try_from(p.words).unwrap_or(0), "word", "words"));
        words.map_or_else(|| links.clone(), |words| format!("{links} · {words}"))
    };
    let ties = move || ties_to_centre(at, scene, id);
    let hint = move || {
        if hovers() {
            "Click to open beside · drag to another dot to relate"
        } else {
            "Tap to open · hold, then drag to relate"
        }
    };
    view! {
        <div class="wa-graph-card" role="tooltip" style=style>
            <p class="wa-graph-card__kind">{kind}</p>
            <p class="wa-graph-card__title">{title}</p>
            {move || summary().map(|s| view! { <p class="wa-graph-card__summary">{s}</p> })}
            {ties}
            <p class="wa-graph-card__facts">{facts}</p>
            <p class="wa-graph-card__hint">{hint}</p>
        </div>
    }
}

/// Whether the main pointer can hover (a mouse or touchpad, not a finger).
fn hovers() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(hover: hover)").ok().flatten())
        .is_some_and(|query| query.matches())
}

/// "mentor of Iris": how the page relates to the page in the middle.
fn ties_to_centre(at: Stage, scene: Scene, id: PageId) -> Option<impl IntoView> {
    let centre = scene.centre.get().filter(|c| *c != id)?;
    let name = at.index(centre).and_then(|c| {
        at.nodes
            .with_value(|all| all.get(c).map(|d| shown_title(&d.title)))
    })?;
    let said = scene.ties.with(|ties| roles(ties, id, centre));
    let rows = said
        .into_iter()
        .map(|role| view! { <li>{format!("{role} {name}")}</li> })
        .collect_view();
    Some(view! { <ul class="wa-graph-card__ties">{rows}</ul> })
}

/// The words of the line the mouse rests on, at its middle.
#[component]
pub fn LineTip(
    /// The stage.
    at: Stage,
    /// The screen's shared state.
    scene: Scene,
) -> impl IntoView {
    let found = Memo::new(move |_| {
        let i = at.line.get()?;
        let edge = at.edges.with(|edges| edges.get(i).copied())?;
        at.nodes.with_value(|nodes| {
            let a = nodes.get(usize::try_from(edge.from).ok()?)?;
            let b = nodes.get(usize::try_from(edge.to).ok()?)?;
            let text = scene.ties.with(|ties| line_text(ties, a, b));
            Some((text, f64::midpoint(a.x, b.x), f64::midpoint(a.y, b.y)))
        })
    });
    move || {
        found.get().map(|(text, x, y)| {
            let (left, top) = at.camera.get().to_screen(x, y, at.size.get());
            let style = format!("left: {left:.0}px; top: {top:.0}px");
            view! { <p class="wa-graph-tip" role="tooltip" style=style>{text}</p> }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::place;

    #[test]
    fn the_card_stays_on_the_stage() {
        let stage = (1000.0, 700.0);
        assert_eq!(
            place((100.0, 100.0), stage, false),
            (118.0, 118.0),
            "below right"
        );
        let (left, top) = place((950.0, 650.0), stage, false);
        assert!(
            left + 288.0 <= 950.0 && top + 176.0 <= 650.0,
            "flipped: {left} {top}"
        );
        let phone = (390.0, 600.0);
        assert_eq!(
            place((100.0, 500.0), phone, true),
            (8.0, 8.0),
            "dot low: card on top"
        );
        assert_eq!(
            place((100.0, 100.0), phone, true).1,
            600.0 - 176.0 - 8.0,
            "and the other way"
        );
    }
}
