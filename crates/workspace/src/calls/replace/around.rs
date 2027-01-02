//! The words around a place, as the writer reads them: links as what they show, comments
//! left out, unless the place is in one.

use core::ops::Range;

use wa_api::Excerpt;
use wa_domain::{Link, LooseEndKind, find_links, loose_ends};

use crate::backlinks::shown;
use crate::state::State;

/// Characters kept before a place.
const BEFORE: usize = 60;

/// A text whose places are shown.
pub(in crate::calls) struct Around<'a> {
    state: &'a State,
    text: &'a str,
    links: Vec<Link>,
    comments: Vec<Range<usize>>,
}

/// What stands before and after a place on its line.
pub(in crate::calls) struct Sides {
    pub(super) before: String,
    pub(super) after: String,
    /// The place is in a comment.
    pub(in crate::calls) comment: bool,
}

impl<'a> Around<'a> {
    pub(in crate::calls) fn new(state: &'a State, text: &'a str) -> Self {
        let comments = loose_ends(text).into_iter();
        Self {
            state,
            text,
            links: find_links(text),
            comments: comments
                .filter(|it| it.kind == LooseEndKind::Comment)
                .map(|it| it.start..it.end)
                .collect(),
        }
    }

    /// `at`, widened over every link it only partly covers, so no link markup shows. A place
    /// inside one link stays as it is.
    pub(in crate::calls) fn whole_links(&self, at: &Range<usize>) -> Range<usize> {
        let mut whole = at.clone();
        for link in &self.links {
            let inside = link.start < at.start && at.end < link.end;
            if !inside && link.start < at.end && at.start < link.end {
                whole = whole.start.min(link.start)..whole.end.max(link.end);
            }
        }
        whole
    }

    /// Both sides of `at`, whole up to the ends of its line or comment.
    pub(in crate::calls) fn sides(&self, at: &Range<usize>) -> Sides {
        let part = |range: Range<usize>| self.text.get(range).unwrap_or_default();
        let mut span = part(0..at.start).rfind('\n').map_or(0, |at| at + 1)
            ..part(at.end..self.text.len())
                .find('\n')
                .map_or(self.text.len(), |to| at.end + to);
        let holds = |range: &&Range<usize>| range.start < at.start && at.end <= range.end;
        let comment = self.comments.iter().find(holds);
        if let Some(comment) = comment {
            let inside = comment.start + 2;
            let closed = part(inside..comment.end).ends_with("%%");
            let end = comment.end - if closed { 2 } else { 0 };
            span = span.start.max(inside)..span.end.min(end);
        }
        let link = self
            .links
            .iter()
            .find(|link| link.start < at.start && at.end < link.end);
        let (before, after) = link.map_or_else(
            || {
                let read = |range| self.read(range, comment.is_some());
                (read(span.start..at.start), read(at.end..span.end))
            },
            |link| {
                let bar = part(link.start..link.end).find('|');
                let label = link.start + bar.map_or(2, |bar| bar + 1);
                let before = self.read(span.start..link.start, comment.is_some());
                let after = self.read(link.end..span.end, comment.is_some());
                (
                    [&before, part(label..at.start)].concat(),
                    [part(at.end..link.end - 2), &after].concat(),
                )
            },
        );
        Sides {
            before,
            after,
            comment: comment.is_some(),
        }
    }

    /// The excerpt for a place with these `sides`.
    pub(in crate::calls) fn excerpt(&self, at: &Range<usize>, sides: &Sides) -> Excerpt {
        let found = self.text.get(at.clone()).unwrap_or_default();
        shown(self.state, [&sides.before, found, &sides.after], BEFORE)
    }

    /// `range` without its comments, unless `all` of it is wanted.
    fn read(&self, range: Range<usize>, all: bool) -> String {
        let mut out = String::new();
        let mut from = range.start;
        let cut = |comment: &&Range<usize>| {
            !all && comment.end > range.start && comment.start < range.end
        };
        for comment in self.comments.iter().filter(cut) {
            out.push_str(self.text.get(from..comment.start).unwrap_or_default());
            from = comment.end;
        }
        out.push_str(self.text.get(from..range.end).unwrap_or_default());
        out
    }
}
