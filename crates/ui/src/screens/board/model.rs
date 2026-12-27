//! The corkboard as sections of cards, and where a card may go. Pure.

use wa_api::{CreatePage, MovePage};
use wa_domain::{KindKey, PageId};

use crate::screens::binder::tree::{Outline, Row, held, holder};

/// Cards that follow each other under one parent, below the heading that starts them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Section {
    /// Tells it from the others while cards move.
    pub key: String,
    /// The part or chapter that starts here; none when cards go on under an earlier one.
    pub heading: Option<Row>,
    /// Where its cards sit in the binder.
    pub parent: Option<PageId>,
    /// The kind of that page.
    pub parent_kind: Option<KindKey>,
    /// The cards, in reading order.
    pub cards: Vec<Row>,
}

/// A place between cards: before card `index` of a section, or after its last one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    /// The section, by position.
    pub section: usize,
    /// How many of its cards come before.
    pub index: usize,
}

/// The sections of the book, in reading order.
///
/// A page with pages under it is a heading. So is an empty part or chapter while others
/// hold pages: scenes can go there. In a book written straight into chapters, chapters are
/// the cards.
pub fn sections(outline: &Outline) -> Vec<Section> {
    let mut out: Vec<Section> = Vec::new();
    let book = outline.book.as_ref();
    for row in &outline.rows {
        if is_heading(outline, row) {
            out.push(Section {
                key: row.page.id.to_string(),
                heading: Some(row.clone()),
                parent: Some(row.page.id),
                parent_kind: Some(row.page.kind.clone()),
                cards: Vec::new(),
            });
            continue;
        }
        if let Some(last) = out.last_mut().filter(|last| last.parent == row.parent) {
            last.cards.push(row.clone());
            continue;
        }
        let holder = outline
            .rows
            .iter()
            .find(|it| Some(it.page.id) == row.parent);
        let kind = holder.map(|it| &it.page).or(book).map(|it| it.kind.clone());
        let nth = out.iter().filter(|it| it.parent == row.parent).count();
        out.push(Section {
            key: format!("{:?}-{nth}", row.parent),
            heading: None,
            parent: row.parent,
            parent_kind: kind.filter(|_| row.parent.is_some()),
            cards: vec![row.clone()],
        });
    }
    out
}

fn is_heading(outline: &Outline, row: &Row) -> bool {
    let kind = &row.page.kind;
    let holds = held(kind.as_str()).is_some();
    row.children > 0
        || (holds
            && row.total == 0
            && outline
                .rows
                .iter()
                .any(|it| it.page.kind == *kind && it.children > 0))
}

impl Section {
    /// Whether the end of this section can take a card: it has some, or nothing at all under
    /// its heading (a part's end lies after its chapters, somewhere else on the board).
    fn is_open(&self) -> bool {
        !self.cards.is_empty() || self.heading.as_ref().is_none_or(|row| row.children == 0)
    }

    /// Whether `card` may go here: among its own kind, or under the kind that holds it.
    pub fn takes(&self, card: &Row) -> bool {
        let parent = self.parent_kind.as_ref().map(KindKey::as_str);
        let kind = &card.page.kind;
        self.is_open()
            && (self.parent == card.parent
                || self.cards.iter().any(|it| it.page.kind == *kind)
                || (parent.is_some() && parent == holder(kind.as_str())))
    }

    /// The page before which a card goes to be number `index` here.
    fn before(&self, index: usize) -> Option<PageId> {
        let card = self.cards.get(index).map(|card| card.page.id);
        card.or_else(|| self.cards.last()?.next)
    }

    /// The kind of page "New" makes here, if any.
    pub fn new_kind(&self) -> Option<KindKey> {
        if !self.is_open() {
            return None;
        }
        if let Some(last) = self.cards.last() {
            return Some(last.page.kind.clone());
        }
        let inner = held(self.parent_kind.as_ref()?.as_str())?;
        KindKey::new(inner).ok()
    }

    /// The call that adds an empty card at the end.
    pub fn add(&self) -> Option<CreatePage> {
        Some(CreatePage {
            kind: self.new_kind()?,
            title: String::new(),
            parent: self.parent,
            after: self.cards.last().map(|card| card.page.id),
        })
    }
}

/// The card `id` and where it is.
pub fn find(sections: &[Section], id: PageId) -> Option<(&Row, Spot)> {
    sections.iter().enumerate().find_map(|(section, it)| {
        let index = it.cards.iter().position(|card| card.page.id == id)?;
        Some((it.cards.get(index)?, Spot { section, index }))
    })
}

/// The move that puts card `id` at `spot`; `None` where it already is, or may not go.
pub fn put(sections: &[Section], id: PageId, spot: Spot) -> Option<MovePage> {
    let (card, now) = find(sections, id)?;
    let to = sections.get(spot.section)?;
    let stays = now.section == spot.section && (now.index..=now.index + 1).contains(&spot.index);
    if stays || !to.takes(card) {
        return None;
    }
    Some(MovePage {
        id,
        parent: to.parent,
        before: to.before(spot.index),
    })
}

/// The move that takes card `id` one place on (or back), into the next section that takes
/// it at an edge.
pub fn step(sections: &[Section], id: PageId, on: bool) -> Option<MovePage> {
    let (card, now) = find(sections, id)?;
    let own = sections.get(now.section)?;
    let spot = if on && now.index + 1 < own.cards.len() {
        Spot {
            index: now.index + 2,
            ..now
        }
    } else if !on && now.index > 0 {
        Spot {
            index: now.index - 1,
            ..now
        }
    } else {
        let fits = |(_, it): &(usize, &Section)| it.takes(card);
        let mut all = sections.iter().enumerate();
        let found = if on {
            all.skip(now.section + 1).find(fits)
        } else {
            all.by_ref().take(now.section).filter(fits).last()
        };
        let (section, it) = found?;
        Spot {
            section,
            index: if on { 0 } else { it.cards.len() },
        }
    };
    put(sections, id, spot)
}

/// The move that takes card `id` back to where it is now.
pub fn back(sections: &[Section], id: PageId) -> Option<MovePage> {
    let (card, _) = find(sections, id)?;
    Some(MovePage {
        id,
        parent: card.parent,
        before: card.next,
    })
}

/// Where card `id` is, for a screen reader: "2 of 5 in Low Water".
pub fn place(sections: &[Section], id: PageId) -> Option<String> {
    let (_, spot) = find(sections, id)?;
    let cards = sections.get(spot.section)?.cards.len();
    let mut above = sections.get(..=spot.section)?.iter().rev();
    let heading = above.find_map(|it| it.heading.as_ref());
    let name = heading.map(|row| crate::screens::page::text::shown_title(&row.page.title));
    let of = format!("{} of {cards}", spot.index + 1);
    Some(name.map_or_else(|| of.clone(), |name| format!("{of} in {name}")))
}

#[cfg(test)]
mod tests;
