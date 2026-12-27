//! Where a dragged card would land, from the boxes of the cards on screen.

use leptos::prelude::GetUntracked;
use wasm_bindgen::JsCast as _;
use web_sys::Element;

use super::super::state::BoardState;
use super::Drag;

/// The strip at the top and bottom that scrolls the board, and the most it scrolls at once.
const EDGE: f64 = 64.0;
const FASTEST: f64 = 14.0;

/// The box of a card on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

/// How much to scroll for a pointer at `y` over a board from `top` to `bottom`: the nearer
/// the edge, the faster.
pub fn scroll_step(y: f64, top: f64, bottom: f64) -> f64 {
    let into = |distance: f64| (1.0 - distance / EDGE).clamp(0.0, 1.0) * FASTEST;
    into(bottom - y) - into(y - top)
}

/// The section a dragged card is over: its position, the boxes of its cards where they
/// belong, and whether they stand side by side. `None` between sections, where the last
/// aim stays.
pub fn section_at(board: BoardState, drag: &Drag) -> Option<(usize, Vec<Rect>, bool)> {
    let body = board.body.get_untracked()?;
    let y = drag.now.1;
    let section = elements(&body, "[data-section]").into_iter().find(|it| {
        let rect = it.get_bounding_client_rect();
        (rect.top()..=rect.bottom()).contains(&y)
    })?;
    let at = section.get_attribute("data-section")?.parse().ok()?;
    let cards: Vec<Rect> = elements(&section, ".wa-board-card")
        .iter()
        .map(|card| {
            let rect = card.get_bounding_client_rect();
            let lifted = card.get_attribute("data-card") == Some(drag.id.to_string());
            let (dx, dy) = if lifted { drag.moved() } else { (0.0, 0.0) };
            Rect {
                left: rect.left() - dx,
                top: rect.top() - dy,
                right: rect.right() - dx,
                bottom: rect.bottom() - dy,
            }
        })
        .collect();
    let width = section.get_bounding_client_rect().width();
    let wide = cards
        .first()
        .is_some_and(|card| (card.right - card.left) * 1.5 < width);
    Some((at, cards, wide))
}

fn elements(under: &Element, selector: &str) -> Vec<Element> {
    let Ok(found) = under.query_selector_all(selector) else {
        return Vec::new();
    };
    (0..found.length())
        .filter_map(|n| found.item(n)?.dyn_into::<Element>().ok())
        .collect()
}

/// How many cards come before a point, in reading order: by halves of a card, left to right
/// when cards stand side by side, else top to bottom.
pub fn insertion(cards: &[Rect], side_by_side: bool, (x, y): (f64, f64)) -> usize {
    let after = |card: &Rect| {
        if side_by_side {
            y > card.bottom || (y >= card.top && x > f64::midpoint(card.left, card.right))
        } else {
            y > f64::midpoint(card.top, card.bottom)
        }
    };
    cards
        .iter()
        .position(|card| !after(card))
        .unwrap_or(cards.len())
}

#[cfg(test)]
mod tests;
