//! The Android keyboard's learning setting.

use serde::{Deserialize, Serialize};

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
