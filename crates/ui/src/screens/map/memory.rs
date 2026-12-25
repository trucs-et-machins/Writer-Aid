//! The view of each map the writer moved, kept until lock. A map the writer never moved is fitted
//! again, so only a moved view is kept.

use std::cell::RefCell;

use wa_domain::PageId;

use crate::view::camera::Camera;

thread_local! {
    static CAMERAS: RefCell<Vec<(PageId, Camera)>> = const { RefCell::new(Vec::new()) };
}

/// The view kept for a map, if the writer moved it.
pub fn camera(id: PageId) -> Option<Camera> {
    CAMERAS.with(|all| {
        all.borrow()
            .iter()
            .find(|(kept, _)| *kept == id)
            .map(|(_, camera)| *camera)
    })
}

/// Keeps the view of a map.
pub fn keep(id: PageId, camera: Camera) {
    CAMERAS.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|(kept, _)| *kept != id);
        all.push((id, camera));
    });
}

/// Drops every kept view (on lock).
pub fn forget() {
    CAMERAS.with(|all| all.borrow_mut().clear());
}
