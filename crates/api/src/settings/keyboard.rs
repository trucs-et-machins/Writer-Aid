//! The Android keyboard: the learning setting, and which keyboard is in use.

use serde::{Deserialize, Serialize};

use crate::Call;

/// What the Android keyboard is asked about learning from what is typed in the app.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyboardLearning {
    /// Asked not to learn (`IME_FLAG_NO_PERSONALIZED_LEARNING`); also when missing.
    #[default]
    Refused,
    /// Left to learn as it does in other apps.
    Allowed,
}

/// The keyboard in use, read each time from the system; `None` where there is none to tell of
/// (desktops) or the system does not say. Works in every session state, stores nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetKeyboard;

/// A keyboard app, as the system names it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keyboard {
    /// Its name, such as "Gboard".
    pub name: String,
    /// It came with the phone, rather than installed later.
    pub built_in: bool,
}

impl Call for GetKeyboard {
    const NAME: &'static str = "keyboard.current";
    type Reply = Option<Keyboard>;
}
