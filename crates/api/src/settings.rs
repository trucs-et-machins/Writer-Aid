//! Per-device preferences. Handled by the app shell; never synced.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use wa_domain::{KindKey, ManuscriptStyle, VaultId};

use crate::Call;

mod cuts;
mod defaults;
mod hat;
mod keyboard;
pub(crate) mod table;

pub use cuts::CutPrefs;
pub use hat::Hat;
pub use keyboard::{GetKeyboard, Keyboard, KeyboardLearning};

/// Color theme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    /// Follow the system.
    #[default]
    System,
    /// Always light.
    Light,
    /// Always dark.
    Dark,
}

/// Typeface of the editor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EditorFont {
    /// Literata, a book face.
    #[default]
    Serif,
    /// Atkinson Hyperlegible Next.
    Sans,
    /// Atkinson Hyperlegible Mono.
    Mono,
}

/// Typographic conventions applied while typing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Typography {
    /// Curly quotes, em dashes and ellipses.
    #[default]
    English,
    /// Also guillemets, and no-break spaces before `; : ! ?`.
    French,
}

/// Which language's word lists the edit lens uses.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LensLanguage {
    /// Guessed for each page from its common words.
    #[default]
    Auto,
    /// Always English.
    English,
    /// Always French.
    French,
}

/// How Markdown markup (`*`, `_`, `#`, `>`, link brackets) shows in the editor. Stored under
/// the names of the old on/off switch: `rendered` (on) is `Hidden`, `shown` (off, which kept
/// the styling) is `Everywhere`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Markup {
    /// Styled, with markup hidden except on the lines being edited (live preview).
    #[default]
    #[serde(rename = "rendered")]
    Hidden,
    /// Styled, with markup dimmed but shown on every line.
    #[serde(rename = "shown")]
    Everywhere,
    /// Shown as typed, without styling.
    Plain,
}

/// Which bundled dictionaries check spelling. Kept per device, and so per vault: a device
/// holds one vault, and forgetting it removes its settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Spelling {
    /// No checking by Writer Aid (the system's own checker may still run).
    Off,
    /// American and British English.
    #[default]
    English,
    /// French.
    French,
    /// English and French: a word is right in either.
    Both,
}

/// How the editor looks and behaves.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EditorPrefs {
    /// Editor typeface.
    pub font: EditorFont,
    /// Editor text size in CSS pixels.
    pub font_size: u8,
    /// Dim every paragraph except the current one.
    pub focus_mode: bool,
    /// Keep the current line in the middle of the screen.
    pub typewriter: bool,
    /// Typographic conventions while typing. Missing in files written before 0.4: English.
    #[serde(default)]
    pub typography: Typography,
    /// Edit lens word lists. Missing in files written before 0.4: guessed per page.
    #[serde(default)]
    pub lens_language: LensLanguage,
    /// How Markdown markup shows. Missing in files written before 0.5: hidden.
    #[serde(default)]
    pub markup: Markup,
    /// Spelling dictionaries. Missing in files written before 0.5: English.
    #[serde(default)]
    pub spelling: Spelling,
    /// Reading marks on the editor's text. Missing in files written before 0.5: shown.
    #[serde(default)]
    pub marks: MarksInEditor,
    /// The hat each session starts in. Missing in files written before 0.6: Edit.
    #[serde(default)]
    pub hat: Hat,
}

/// Whether the editor highlights reading marks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MarksInEditor {
    /// Highlighted on the text.
    #[default]
    Shown,
    /// Not shown.
    Hidden,
}

impl Default for EditorPrefs {
    fn default() -> Self {
        Self {
            font: EditorFont::Serif,
            font_size: 19,
            focus_mode: false,
            typewriter: false,
            typography: Typography::English,
            lens_language: LensLanguage::Auto,
            markup: Markup::Hidden,
            spelling: Spelling::English,
            marks: MarksInEditor::Shown,
            hat: Hat::Edit,
        }
    }
}

/// Pane sizes of wide windows, in CSS pixels. The UI keeps them within its own limits.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LayoutPrefs {
    /// Width of the page list (binder or wiki).
    pub list_width: u16,
    /// Width of the Details panel when unfolded.
    pub details_width: u16,
    /// The Details panel is folded to a thin strip.
    pub details_folded: bool,
}

impl Default for LayoutPrefs {
    fn default() -> Self {
        Self {
            list_width: 320,
            details_width: 300,
            details_folded: false,
        }
    }
}

/// Preferences of this device.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Color theme.
    pub theme: Theme,
    /// Editor look and behavior.
    pub editor: EditorPrefs,
    /// Minutes of inactivity before locking, 1 to 60.
    pub auto_lock_minutes: u16,
    /// Android: hide content from screenshots, recent apps and on-screen assistants.
    pub privacy_shield: bool,
    /// Lock after 30 seconds without use and as soon as the app leaves the screen, instead
    /// of `auto_lock_minutes` and a minute in the background. Missing before 0.5: off.
    #[serde(default)]
    pub quick_lock: bool,
    /// Pane sizes and the folded Details panel. Missing in files written before 0.5.
    #[serde(default)]
    pub layout: LayoutPrefs,
    /// Name, contact and font for the standard manuscript. Missing in older files.
    #[serde(default)]
    pub manuscript: ManuscriptStyle,
    /// The wiki table of each kind (columns and sort). Missing before 0.6.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tables: BTreeMap<KindKey, table::TableView>,
    /// Android: whether the keyboard is asked not to learn from what is typed in the app.
    #[serde(default)]
    pub keyboard_learning: KeyboardLearning,
    /// Vaults for which the writer chose "import anyway" for the first picture on this device.
    /// Only the vault ids; missing in files written before this release, and omitted when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub import_anyway: Vec<VaultId>,
    /// The darlings jar (ADR 0037). Missing in files written before it: on.
    #[serde(default)]
    pub cuts: CutPrefs,
}

/// Asks for this device's settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSettings;

impl Call for GetSettings {
    const NAME: &'static str = "settings.get";
    type Reply = Settings;
}

/// Replaces this device's settings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetSettings {
    /// New settings.
    pub settings: Settings,
}

impl Call for SetSettings {
    const NAME: &'static str = "settings.set";
    type Reply = ();
}

#[cfg(test)]
mod tests;
