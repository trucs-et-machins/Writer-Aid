//! Dragging a card: with the mouse or a pen from anywhere on it, with a finger from its
//! handle, so that the board still scrolls. Near the top or bottom edge it scrolls by itself.

pub mod aim;

use core::time::Duration;

use leptos::prelude::{
    GetUntracked, IntervalHandle, RwSignal, Set, SetValue, StoredValue, Update, UpdateValue, With,
    WithUntracked, set_interval_with_handle,
};
use wa_domain::PageId;
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{Element, PointerEvent};

use self::aim::{insertion, scroll_step, section_at};
use super::model::{self, Spot};
use super::state::BoardState;

/// How far a press moves before it is a drag, in pixels.
const FAR: f64 = 6.0;
const TICK: Duration = Duration::from_millis(16);

/// A card being pressed or dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    /// The card.
    pub id: PageId,
    /// Where the press began, in window pixels.
    pub from: (f64, f64),
    /// Where it is now.
    pub now: (f64, f64),
    /// How far the board was scrolled when it began, and is now.
    pub scrolled: (i32, i32),
    /// It moved far enough: the card follows.
    pub active: bool,
    /// Where it would land.
    pub spot: Option<Spot>,
}

/// The press on the board, if any.
#[derive(Clone, Copy, Debug)]
pub struct Dragging {
    /// The card pressed or dragged.
    pub drag: RwSignal<Option<Drag>>,
    /// Scrolls the board while a card is held near an edge.
    pub timer: StoredValue<Option<IntervalHandle>>,
}

impl Dragging {
    /// Nothing pressed; owned by the calling component.
    pub fn new() -> Self {
        Self {
            drag: RwSignal::new(None),
            timer: StoredValue::new(None),
        }
    }

    /// Whether card `id` is being dragged (tracked).
    pub fn lifts(self, id: PageId) -> bool {
        self.drag
            .with(|drag| drag.is_some_and(|drag| drag.active && drag.id == id))
    }

    /// How far card `id` is from its place, as inline CSS (tracked).
    pub fn style(self, id: PageId) -> String {
        let drag = self
            .drag
            .with(|drag| drag.filter(|it| it.active && it.id == id));
        drag.map_or_else(String::new, |drag| {
            let (x, y) = drag.moved();
            format!("transform: translate({x:.0}px, {y:.0}px)")
        })
    }

    /// Where the dragged card would land (tracked).
    pub fn spot(self) -> Option<Spot> {
        self.drag.with(|drag| drag.filter(|drag| drag.active)?.spot)
    }

    /// Lets go without moving anything; whether a card was being dragged.
    pub fn cancel(self) -> bool {
        self.stop();
        let was = self.drag.try_get_untracked().flatten();
        let _gone = self.drag.try_set(None);
        was.is_some_and(|drag| drag.active)
    }

    fn stop(self) {
        if let Some(timer) = self.timer.try_update_value(Option::take).flatten() {
            timer.clear();
        }
    }
}

impl Default for Dragging {
    fn default() -> Self {
        Self::new()
    }
}

impl Drag {
    /// How far the card is from its place on the board.
    pub fn moved(&self) -> (f64, f64) {
        let scrolled = f64::from(self.scrolled.1 - self.scrolled.0);
        (
            self.now.0 - self.from.0,
            self.now.1 - self.from.1 + scrolled,
        )
    }
}

/// Where a pointer event happened in the window.
fn point(event: &PointerEvent) -> (f64, f64) {
    (f64::from(event.client_x()), f64::from(event.client_y()))
}

fn closest(event: &PointerEvent, selector: &str) -> Option<Element> {
    let target = event.target()?.dyn_into::<Element>().ok()?;
    target.closest(selector).ok().flatten()
}

/// A press on card `id`: maybe the start of a drag. Not on its menu or a field, and with a
/// finger only on the handle.
pub fn down(event: &PointerEvent, board: BoardState, id: PageId) {
    let handle = closest(event, ".wa-board-card__handle").is_some();
    let finger = event.pointer_type() == "touch";
    let taken = closest(event, "input, textarea, .wa-board-card__more").is_some();
    if event.button() != 0 || taken || (finger && !handle) {
        return;
    }
    let scrolled = board.scroll_top();
    board.dragging.drag.set(Some(Drag {
        id,
        from: point(event),
        now: point(event),
        scrolled: (scrolled, scrolled),
        active: false,
        spot: None,
    }));
}

/// The pointer moves: past a few pixels the card follows it.
pub fn moved(event: &PointerEvent, board: BoardState) {
    let Some(mut drag) = board.dragging.drag.get_untracked() else {
        return;
    };
    if event.buttons() == 0 {
        board.dragging.cancel();
        return;
    }
    drag.now = point(event);
    if !drag.active {
        let (x, y) = drag.moved();
        if x.hypot(y) < FAR {
            return;
        }
        drag.active = true;
        if let Some(card) = closest(event, ".wa-board-card") {
            let _kept: Result<(), JsValue> = card.set_pointer_capture(event.pointer_id());
        }
        let timer = set_interval_with_handle(move || scroll(board), TICK).ok();
        board.dragging.timer.set_value(timer);
    }
    aim(board, drag);
}

/// The pointer lets go: the card goes where it was aimed.
pub fn up(board: BoardState) {
    let drag = board.dragging.drag.get_untracked();
    board.dragging.cancel();
    if let Some(drag) = drag.filter(|drag| drag.active)
        && let Some(spot) = drag.spot
        && let Some(call) = board
            .sections
            .with_untracked(|it| model::put(it, drag.id, spot))
    {
        board.shift(call, false);
    }
}

/// Scrolls while the card is held near an edge.
fn scroll(board: BoardState) {
    let (Some(Some(mut drag)), Some(Some(body))) = (
        board.dragging.drag.try_get_untracked(),
        board.body.try_get_untracked(),
    ) else {
        return;
    };
    let rect = body.get_bounding_client_rect();
    let step = scroll_step(drag.now.1, rect.top(), rect.bottom());
    if step != 0.0 {
        body.scroll_by_with_x_and_y(0.0, step);
        drag.scrolled.1 = body.scroll_top();
        aim(board, drag);
    }
}

/// Notes where the card would land.
fn aim(board: BoardState, mut drag: Drag) {
    if let Some(over) = section_at(board, &drag) {
        drag.spot = board.sections.with_untracked(|sections| {
            let to = sections.get(over.0)?;
            let (card, _) = model::find(sections, drag.id)?;
            to.takes(card).then(|| Spot {
                section: over.0,
                index: insertion(&over.1, over.2, drag.now),
            })
        });
    }
    board.dragging.drag.update(|slot| {
        if slot.is_some() {
            *slot = Some(drag);
        }
    });
}
