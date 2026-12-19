//! What the graph's address asks for: the centre (`?of=`), a hop choice (`?hops=`, for
//! shots), and the call that reads the graph. Pure.
//!
//! The centre comes from the address alone, never from the remembered view: `/graph`, as
//! the wiki opens it, is always the whole vault.

use wa_api::GetGraph;
use wa_domain::{KindKey, PageId};

use crate::screens::page::page_id;
use crate::screens::search::kit::raw_param;

/// The address of the whole-vault graph.
pub const WHOLE: &str = "/graph";

/// The page the address centres on, if any.
pub fn centre_in(search: &str) -> Option<PageId> {
    page_id(raw_param(search, "of")?)
}

/// The hop choice the address asks for (`1`, `2`, `3` or `all`), else the `kept` one.
pub fn hops_in(search: &str, kept: Option<u8>) -> Option<u8> {
    match raw_param(search, "hops") {
        Some("all") => None,
        Some(n) => n.parse().ok().filter(|n| (1..=3).contains(n)).or(kept),
        None => kept,
    }
}

/// The call for this graph; hops only count around a centre.
pub fn ask(centre: Option<PageId>, hops: Option<u8>, hidden: Vec<KindKey>) -> GetGraph {
    GetGraph {
        center: centre,
        hops: hops.filter(|_| centre.is_some()),
        hidden,
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::{ask, centre_in, hops_in};
    use crate::screens::graph::follow::shot_of;
    use crate::screens::graph::memory::{self, Filters, keep_camera, keep_filters};
    use crate::screens::graph::view::Camera;

    #[test]
    fn the_wiki_entry_opens_the_whole_graph_after_a_centred_one() {
        let iris = PageId::from_bytes([7; 16]);
        let search = format!("?of={iris}");
        assert_eq!(centre_in(&search), Some(iris), "centred by the address");
        keep_filters(Filters {
            hops: Some(1),
            ..Filters::default()
        });
        let moved = Camera {
            x: 3.0,
            y: 1.0,
            scale: 2.0,
        };
        keep_camera(shot_of(Some(iris), Some(1), &[]), moved);
        let kept = memory::filters();
        assert_eq!(centre_in(""), None, "no `of`: no centre");
        let call = ask(centre_in(""), kept.hops, kept.hidden);
        assert_eq!((call.center, call.hops), (None, None), "the whole vault");
        let shot = shot_of(None, kept.hops, &[]);
        assert_eq!(memory::camera(&shot), None, "not the centred view");
        memory::forget();
    }

    #[test]
    fn hops_come_from_the_address_or_not_at_all() {
        assert_eq!(hops_in("?of=x&hops=all", Some(2)), None, "all");
        assert_eq!(hops_in("?hops=3", None), Some(3), "three");
        assert_eq!(hops_in("?hops=9", Some(1)), Some(1), "out of range");
        assert_eq!(hops_in("?of=x", Some(2)), Some(2), "not asked: kept");
        let centre = Some(PageId::from_bytes([1; 16]));
        assert_eq!(
            ask(centre, None, Vec::new()).hops,
            None,
            "all around a centre"
        );
        assert_eq!(ask(centre, Some(2), Vec::new()).hops, Some(2), "kept");
    }
}
