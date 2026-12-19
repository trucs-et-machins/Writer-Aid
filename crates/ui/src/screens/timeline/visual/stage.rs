//! The field's live state, shared by its handlers: size, the span of story time on the axis,
//! the scroll across lanes, which way time runs, and the pointers pressed.

use leptos::html::Div;
use leptos::prelude::{
    GetUntracked, GetValue, NodeRef, RwSignal, Set, StoredValue, Update, UpdateValue,
};

use super::axis::{Span, clamp_scroll};
use super::input::Hit;
use crate::screens::graph::gesture::Pointers;
use crate::screens::graph::stage::measure;
use crate::screens::graph::view::Point;

/// The field's live state.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The field element (lanes and blocks).
    pub node: NodeRef<Div>,
    /// Its size in pixels.
    pub size: RwSignal<Point>,
    /// Story time on the axis.
    pub span: RwSignal<Span>,
    /// Pixels of lanes scrolled away.
    pub scroll: RwSignal<f64>,
    /// All the lanes together, in pixels.
    pub content: RwSignal<f64>,
    /// Time runs down (phones) rather than across.
    pub vertical: RwSignal<bool>,
    /// The pointers pressed.
    pub pointers: StoredValue<Pointers>,
    /// The press in progress, and whether the view is still the fitted one.
    pub press: StoredValue<Press>,
}

/// What the field remembers between events.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Press {
    /// What the press began on.
    pub hit: Option<Hit>,
    /// Counts presses, so a long-press timer acts only on its own press.
    pub count: u32,
    /// Whether the view is still the fitted one (a resize fits again).
    pub fitted: bool,
}

impl Stage {
    /// A stage showing `span`, time running down when `vertical`.
    pub fn new(span: Span, vertical: bool) -> Self {
        Self {
            node: NodeRef::new(),
            size: RwSignal::new((800.0, 400.0)),
            span: RwSignal::new(span),
            scroll: RwSignal::new(0.0),
            content: RwSignal::new(0.0),
            vertical: RwSignal::new(vertical),
            pointers: StoredValue::new(Pointers::default()),
            press: StoredValue::new(Press {
                fitted: true,
                ..Press::default()
            }),
        }
    }

    /// The length along time now (untracked).
    pub fn length(self) -> f64 {
        lengths(self.size.get_untracked(), self.vertical.get_untracked()).0
    }

    /// Splits a stage point into along time and across lanes.
    pub fn split(self, (x, y): Point) -> Point {
        if self.vertical.get_untracked() {
            (y, x)
        } else {
            (x, y)
        }
    }

    /// Fits days `first` to `last` along the axis.
    pub fn fit(self, (first, last): (f64, f64)) {
        self.remeasure();
        self.span.set(Span::fit(first, last, self.length()));
        self.set_fitted(true);
    }

    /// Zooms by `factor` around a pixel along the axis (the middle without one).
    pub fn zoom(self, factor: f64, at: Option<f64>) {
        let at = at.unwrap_or_else(|| self.length() / 2.0);
        self.span.update(|s| *s = s.zoom(factor, at));
        self.set_fitted(false);
    }

    /// Moves time by a drag of `along` pixels and scrolls the lanes by `across`.
    pub fn pan(self, along: f64, across: f64) {
        if along.abs() > 0.0 {
            self.span.update(|s| *s = s.pan(along));
            self.set_fitted(false);
        }
        if across.abs() > 0.0 {
            self.scroll_by(across);
        }
    }

    /// Scrolls the lanes by `px`, kept inside them.
    pub fn scroll_by(self, px: f64) {
        let view = lengths(self.size.get_untracked(), self.vertical.get_untracked()).1;
        let content = self.content.get_untracked();
        self.scroll
            .update(|s| *s = clamp_scroll(*s + px, content, view));
    }

    /// Centres the axis on `day`, showing about `days`.
    pub fn show(self, day: f64, days: f64) {
        self.remeasure();
        self.span.set(Span::around(day, days, self.length()));
        self.set_fitted(false);
    }

    /// Takes the field's new size.
    pub fn remeasure(self) {
        if let Some(now) = measure(self.node)
            && now != self.size.get_untracked()
        {
            self.size.set(now);
        }
    }

    /// Starts a new press.
    pub fn press(self, hit: Option<Hit>) -> u32 {
        self.press.update_value(|p| {
            p.hit = hit;
            p.count = p.count.wrapping_add(1);
        });
        self.press.get_value().count
    }

    /// Whether the view is still the fitted one.
    pub fn fitted(self) -> bool {
        self.press.try_get_value().is_some_and(|p| p.fitted)
    }

    /// Marks the view as fitted, or moved by the writer.
    pub fn set_fitted(self, fitted: bool) {
        self.press.update_value(|p| p.fitted = fitted);
    }
}

/// The field's length along time and across the lanes, in pixels.
pub const fn lengths(size: Point, vertical: bool) -> (f64, f64) {
    if vertical { (size.1, size.0) } else { size }
}
