//! The view of each map the writer moved, kept until lock. A map the writer never moved is fitted
//! again, so only a moved view is kept; a new picture is fitted, whatever the view was.

use std::cell::RefCell;

use wa_domain::{ImageId, PageId};

use crate::view::camera::Camera;

/// A map and the picture it showed.
pub type Shown = (PageId, Option<ImageId>);

thread_local! {
    static CAMERAS: RefCell<Vec<(Shown, Camera)>> = const { RefCell::new(Vec::new()) };
}

/// The view kept for a map with this picture, if the writer moved it.
pub fn camera(shown: Shown) -> Option<Camera> {
    CAMERAS.with(|all| {
        all.borrow()
            .iter()
            .find(|(kept, _)| *kept == shown)
            .map(|(_, camera)| *camera)
    })
}

/// Keeps the view of a map; a view of an earlier picture goes.
pub fn keep(shown: Shown, camera: Camera) {
    CAMERAS.with(|all| {
        let mut all = all.borrow_mut();
        all.retain(|(kept, _)| kept.0 != shown.0);
        all.push((shown, camera));
    });
}

/// Drops every kept view (on lock).
pub fn forget() {
    CAMERAS.with(|all| all.borrow_mut().clear());
}

#[cfg(test)]
mod tests {
    use wa_domain::Id;

    use super::{camera, forget, keep};
    use crate::view::camera::Camera;

    #[test]
    fn a_moved_view_is_kept_for_its_picture_only() {
        let map = Id::from_bytes([1; 16]);
        let (old, new) = (Some(Id::from_bytes([2; 16])), Some(Id::from_bytes([3; 16])));
        let moved = Camera {
            x: 5.0,
            ..Camera::default()
        };
        keep((map, old), moved);
        assert_eq!(camera((map, old)), Some(moved), "same picture");
        assert_eq!(camera((map, new)), None, "a new picture is fitted");
        keep((map, new), Camera::default());
        assert_eq!(camera((map, old)), None, "the earlier view is gone");
        forget();
        assert_eq!(camera((map, new)), None, "lock");
    }
}
