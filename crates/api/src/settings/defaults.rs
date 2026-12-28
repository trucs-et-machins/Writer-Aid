//! The preferences of a fresh install, as this build starts with them.

use std::collections::BTreeMap;

use wa_domain::ManuscriptStyle;

use super::{CutPrefs, EditorPrefs, KeyboardLearning, LayoutPrefs, Settings, Theme};

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            editor: EditorPrefs::default(),
            auto_lock_minutes: 10,
            privacy_shield: true,
            quick_lock: false,
            layout: LayoutPrefs::default(),
            manuscript: ManuscriptStyle::default(),
            tables: BTreeMap::new(),
            keyboard_learning: KeyboardLearning::Refused,
            import_anyway: Vec::new(),
            cuts: CutPrefs::default(),
        }
    }
}
