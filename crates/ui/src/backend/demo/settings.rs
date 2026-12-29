//! The device settings the demo starts with.

use wa_api::{Markup, Settings};

use super::flag;

/// Settings of the demo device: `?folded` folds the Details panel, `?panes=wide` widens
/// the page list and the Details panel, `?markdown=everywhere|plain` shows Markdown symbols.
pub fn starting() -> Settings {
    let mut settings = Settings::default();
    settings.layout.details_folded = flag("folded");
    if crate::start::pairs(&crate::start::search()).any(|pair| pair == ("panes", "wide")) {
        settings.layout.list_width = 400;
        settings.layout.details_width = 420;
    }
    for (key, value) in crate::start::pairs(&crate::start::search()) {
        match (key, value) {
            ("markdown", "everywhere") => settings.editor.markup = Markup::Everywhere,
            ("markdown", "plain") => settings.editor.markup = Markup::Plain,
            _ => {},
        }
    }
    settings
}
