//! `Debug` for the open workspace: counts only, never the text of a page.

use core::fmt;

use crate::workspace::Workspace;

impl<S> fmt::Debug for Workspace<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Workspace")
            .field("pages", &self.state.pages.len())
            .field("snapshots", &self.state.snapshots.len())
            .field("devices", &self.state.devices.len())
            .field("marks", &self.state.marks.len())
            .field("relations", &self.state.relations.len())
            .finish_non_exhaustive()
    }
}
