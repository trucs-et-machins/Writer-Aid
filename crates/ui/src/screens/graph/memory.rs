//! The graph's view, remembered on this device while the vault stays open.
//!
//! Hops, hidden kinds, which lines show, and where each graph was zoomed and moved to.
//! In memory only (it names pages), forgotten when the vault locks.

use std::cell::RefCell;

use wa_domain::{KindKey, PageId};

use super::view::Camera;

/// How many graphs keep their zoom and position.
const KEPT: usize = 24;

/// Which lines the graph draws.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lines {
    /// Links and relationships.
    #[default]
    All,
    /// Only relationships.
    Relations,
    /// Only plain links.
    Links,
}

/// The filters, shared by every graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Filters {
    /// Links away from the centre (`None`: any distance).
    pub hops: Option<u8>,
    /// Kinds left out.
    pub hidden: Vec<KindKey>,
    /// Which lines show.
    pub lines: Lines,
}

impl Default for Filters {
    fn default() -> Self {
        Self {
            hops: Some(2),
            hidden: Vec::new(),
            lines: Lines::All,
        }
    }
}

/// Which laid-out graph a camera belongs to: its centre, hops and hidden kinds.
pub type Shot = (Option<PageId>, Option<u8>, Vec<KindKey>);

#[derive(Default)]
struct Memory {
    filters: Filters,
    cameras: Vec<(Shot, Camera)>,
}

thread_local! {
    static MEMORY: RefCell<Memory> = RefCell::new(Memory::default());
}

/// The filters last used.
pub fn filters() -> Filters {
    MEMORY.with(|m| m.borrow().filters.clone())
}

/// Keeps the filters.
pub fn keep_filters(filters: Filters) {
    MEMORY.with(|m| m.borrow_mut().filters = filters);
}

/// Where this graph was last zoomed and moved to, if the writer moved it.
pub fn camera(shot: &Shot) -> Option<Camera> {
    MEMORY.with(|m| {
        let memory = m.borrow();
        let kept = memory.cameras.iter().find(|(s, _)| s == shot);
        kept.map(|(_, camera)| *camera)
    })
}

/// Keeps where this graph is (the newest first; the oldest are dropped).
pub fn keep_camera(shot: Shot, camera: Camera) {
    MEMORY.with(|m| {
        let cameras = &mut m.borrow_mut().cameras;
        cameras.retain(|(s, _)| *s != shot);
        cameras.insert(0, (shot, camera));
        cameras.truncate(KEPT);
    });
}

/// Forgets everything; called when the vault locks.
pub fn forget() {
    MEMORY.with(|m| *m.borrow_mut() = Memory::default());
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::{Filters, Lines, camera, filters, forget, keep_camera, keep_filters};
    use crate::screens::graph::view::Camera;

    #[test]
    fn the_view_is_kept_until_the_vault_locks() {
        let shot = (Some(PageId::from_bytes([1; 16])), Some(2), Vec::new());
        let moved = Camera {
            x: 4.0,
            y: 2.0,
            scale: 0.5,
        };
        keep_camera(shot.clone(), moved);
        assert_eq!(camera(&shot), Some(moved), "kept");
        assert_eq!(camera(&(None, None, Vec::new())), None, "per graph");
        keep_filters(Filters {
            lines: Lines::Relations,
            ..Filters::default()
        });
        assert_eq!(filters().lines, Lines::Relations, "filters kept");
        forget();
        assert_eq!(camera(&shot), None, "forgotten on lock");
        assert_eq!(filters(), Filters::default(), "filters too");
    }
}
