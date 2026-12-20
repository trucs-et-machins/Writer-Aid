//! What the visual timeline shares between its field, axis, card, panel and bar once the
//! board is read: the world, the stage, what is pointed at and open, and the lanes shown.

use std::sync::Arc;

use leptos::prelude::{
    Effect, Get, GetUntracked, Memo, RwSignal, Set, StoredValue, With, WithValue,
};
use wa_domain::PageId;

use super::super::memory::{self, Colour};
use super::axis::Span;
use super::input::Hit;
use super::model::Model;
use super::place::{Item, Lanes, Metrics, View, visible};
use super::stage::{Stage, lengths};
use crate::screens::graph::view::Point;

/// What is open in the side panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Open {
    /// A scene (a block index).
    Scene(usize),
    /// A character (an index into `Model::people`).
    Person(usize),
}

/// The card shown: what, and where on the field it points.
pub type Pointed = Option<(Hit, Point)>;

/// The screen's shared state.
#[derive(Clone, Copy, Debug)]
pub struct Board {
    /// The world.
    pub model: StoredValue<Arc<Model>>,
    /// The field.
    pub stage: Stage,
    /// What has a card.
    pub card: RwSignal<Pointed>,
    /// What is in the side panel.
    pub open: RwSignal<Option<Open>>,
    /// Characters in the order their lanes show.
    pub order: RwSignal<Vec<usize>>,
    /// Characters whose lanes are hidden.
    pub hidden: RwSignal<Vec<usize>>,
    /// The character shown beside "All scenes" on a phone.
    pub picked: RwSignal<Option<usize>>,
    /// Chapter or part colours.
    pub colour: RwSignal<Colour>,
    /// The lanes shown and where they start.
    pub lanes: Memo<Lanes>,
}

impl Board {
    /// The shared state for `model`, with what is remembered.
    pub fn new(model: Arc<Model>, span: Span, vertical: bool) -> Self {
        let kept = memory::kept();
        let index = |id: &PageId| model.people.iter().position(|p| p.page == *id);
        let mut order: Vec<usize> = kept.order.iter().filter_map(index).collect();
        let rest: Vec<usize> = (0..model.people.len())
            .filter(|n| !order.contains(n))
            .collect();
        order.extend(rest);
        let hidden: Vec<usize> = kept.hidden.iter().filter_map(index).collect();
        let picked = kept
            .picked
            .as_ref()
            .and_then(index)
            .or_else(|| order.first().copied());
        let stage = Stage::new(span, vertical);
        let model = StoredValue::new(model);
        let (order, hidden, picked) = (
            RwSignal::new(order),
            RwSignal::new(hidden),
            RwSignal::new(picked),
        );
        let lanes = Memo::new(move |_| lanes_now(stage, order, hidden, picked));
        let board = Self {
            model,
            stage,
            card: RwSignal::new(None),
            open: RwSignal::new(None),
            order,
            hidden,
            picked,
            colour: RwSignal::new(kept.colour),
            lanes,
        };
        board.remember();
        board
    }

    /// Keeps the lanes, colours and span for the session, and the lanes' total size.
    fn remember(self) {
        Effect::new(move |_| {
            let ids = |list: Vec<usize>| -> Vec<PageId> {
                self.model.with_value(|m| {
                    list.iter()
                        .filter_map(|n| m.people.get(*n).map(|p| p.page))
                        .collect()
                })
            };
            let (order, hidden) = (ids(self.order.get()), ids(self.hidden.get()));
            let picked = ids(self.picked.get().into_iter().collect())
                .first()
                .copied();
            let (colour, span) = (self.colour.get(), self.stage.span.get());
            memory::keep(|k| {
                (k.order, k.hidden, k.picked, k.colour) = (order, hidden, picked, colour);
                k.span = Some(span);
            });
        });
        Effect::new(move |_| {
            let total = self.lanes.with(|l| l.total);
            self.stage.content.set(total);
            self.stage.scroll_by(0.0);
        });
    }

    /// The world, untracked.
    pub fn world(self) -> Arc<Model> {
        self.model.with_value(Arc::clone)
    }

    /// Whether the panel shows anything.
    pub fn panel_open(self) -> bool {
        self.open.get_untracked().is_some()
    }
}

/// The lanes shown, in order: those of `order` not `hidden`.
fn shown(order: &[usize], hidden: &[usize]) -> Vec<usize> {
    order
        .iter()
        .copied()
        .filter(|n| !hidden.contains(n))
        .collect()
}

/// The lanes shown now: "All scenes" and the picked character on a phone, else every
/// character not hidden, in order.
fn lanes_now(
    stage: Stage,
    order: RwSignal<Vec<usize>>,
    hidden: RwSignal<Vec<usize>>,
    picked: RwSignal<Option<usize>>,
) -> Lanes {
    let size = stage.size.get();
    if stage.vertical.get() {
        let lanes: Vec<usize> = picked.get().into_iter().collect();
        Lanes::new(
            &lanes,
            Metrics::columns(lengths(size, true).1, lanes.len() + 1),
        )
    } else {
        let lanes = order.with(|o| hidden.with(|h| shown(o, h)));
        Lanes::new(&lanes, Metrics::WIDE)
    }
}

/// What is on screen now.
pub fn items_now(board: Board) -> Vec<Item> {
    let (stage, model, lanes) = (board.stage, board.model, board.lanes);
    let (length, thick) = lengths(stage.size.get(), stage.vertical.get());
    let view = View {
        span: stage.span.get(),
        length,
        scroll: stage.scroll.get(),
        thick,
    };
    lanes.with(|lanes| model.with_value(|m| visible(m, lanes, view)))
}
