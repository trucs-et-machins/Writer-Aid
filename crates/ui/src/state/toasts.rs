//! Toasts: short messages shown by the snackbar, optionally with one action.

use core::time::Duration;

use leptos::prelude::{
    Callback, GetValue, RwSignal, SetValue, StoredValue, Update, With, set_timeout,
};
use wa_api::{ApiError, PageGone, PinRefusal};

use crate::screens::page::scenes;

/// How long a toast stays without an action, and with one.
const PLAIN: Duration = Duration::from_secs(4);
const WITH_ACTION: Duration = Duration::from_secs(8);
/// The longest stay, and the reading time counted for each character.
const LONGEST: Duration = Duration::from_secs(20);
const MS_PER_CHAR: u64 = 60;

/// How long a toast of `text` stays: long enough to read, longer when it holds a button.
pub fn stay(text: &str, action: bool) -> Duration {
    let least = if action { WITH_ACTION } else { PLAIN };
    let chars = u64::try_from(text.chars().count()).unwrap_or(u64::MAX);
    Duration::from_millis(chars.saturating_mul(MS_PER_CHAR)).clamp(least, LONGEST)
}

/// One message.
#[derive(Clone, Debug)]
pub struct Toast {
    /// Identifies it for dismissal.
    pub id: u64,
    /// The words shown.
    pub text: String,
    /// An optional button, such as Undo.
    pub action: Option<ToastAction>,
}

/// The button of a toast.
#[derive(Clone, Debug)]
pub struct ToastAction {
    /// Its label, such as "Undo".
    pub label: &'static str,
    /// What it does.
    pub run: Callback<()>,
}

/// The toast queue. The snackbar shows the newest; each one leaves after [`stay`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Toasts {
    list: RwSignal<Vec<Toast>>,
    next: StoredValue<u64>,
}

impl Toasts {
    /// Shows `text`.
    pub fn show(self, text: impl Into<String>) {
        let _id: u64 = self.push(text.into(), None);
    }

    /// Shows `text` with a button, such as "Moved to trash" with Undo.
    pub fn with_action(self, text: impl Into<String>, label: &'static str, run: Callback<()>) {
        let _id: u64 = self.undoable(text, label, run);
    }

    /// [`Toasts::with_action`] answering its id, to take it away once the button is out of date.
    pub fn undoable(self, text: impl Into<String>, label: &'static str, run: Callback<()>) -> u64 {
        self.push(text.into(), Some(ToastAction { label, run }))
    }

    /// Shows what went wrong, in plain words.
    pub fn error(self, error: &ApiError) {
        self.show(error_text(error));
    }

    /// Removes a toast.
    pub fn dismiss(self, id: u64) {
        self.list.update(|list| list.retain(|toast| toast.id != id));
    }

    /// The toast on screen (tracked).
    pub fn newest(self) -> Option<Toast> {
        self.list.with(|list| list.last().cloned())
    }

    fn push(self, text: String, action: Option<ToastAction>) -> u64 {
        let id = self.next.get_value();
        self.next.set_value(id.wrapping_add(1));
        let time = stay(&text, action.is_some());
        self.list
            .update(|list| list.push(Toast { id, text, action }));
        set_timeout(move || self.dismiss(id), time);
        id
    }
}

/// What to tell the writer when a pin is refused. Never names the label or the page.
fn pin_text(refusal: PinRefusal) -> String {
    match refusal {
        PinRefusal::MapFull => "This map already has 200 pins. Remove one first.".to_owned(),
        PinRefusal::OutsideImage => "That spot is outside the picture.".to_owned(),
        PinRefusal::LabelTooLong => "That label is over 80 characters. Shorten it.".to_owned(),
        PinRefusal::PageUnavailable(PageGone::NotHere) => {
            "That page is not on this device yet. Sync will bring it.".to_owned()
        },
        PinRefusal::PageUnavailable(PageGone::Trashed) => {
            "That page is in the trash. Restore it first.".to_owned()
        },
        PinRefusal::PageUnavailable(PageGone::Purged) => "That page was deleted.".to_owned(),
    }
}

/// A calm sentence for an error. Never repeats details that could hold writing.
pub fn error_text(error: &ApiError) -> String {
    match error {
        ApiError::Locked => "The vault is locked. Unlock it to go on.".to_owned(),
        ApiError::NoVault => "There is no vault on this device yet.".to_owned(),
        ApiError::BadSecret => "That did not unlock the vault. Check it and try again.".to_owned(),
        ApiError::NotFound => "That page is no longer there.".to_owned(),
        ApiError::Invalid(_) => "Something did not add up. Please try again.".to_owned(),
        ApiError::UnknownCall(_) => "This build cannot do that yet.".to_owned(),
        ApiError::Storage(_) => "Could not save. Check the free space, then try again.".to_owned(),
        ApiError::Sync(_) => "Sync did not finish. Your words are safe on this device.".to_owned(),
        ApiError::Unsupported(why) => format!("Not available here: {why}."),
        ApiError::Picture(_) => "That picture cannot be used. Try another file.".to_owned(),
        ApiError::TokenGone => "That picture is no longer picked. Pick it again.".to_owned(),
        ApiError::PictureNotHere => "That picture is not on this device. If sync does not bring it, add it to the map again.".to_owned(),
        ApiError::PictureRemoved => "That picture was removed.".to_owned(),
        ApiError::PictureDamaged => "That picture is damaged and cannot be shown.".to_owned(),
        ApiError::Pin(refusal) => pin_text(*refusal),
        ApiError::Scene(refusal) => scenes::refused(*refusal).to_owned(),
        ApiError::Conflict => "This changed on another device. Look at it again, then save.".to_owned(),
        ApiError::OldDevices { devices: _devices } => {
            "Update your older devices first: they cannot show pictures or pins. Or choose to go on anyway."
                .to_owned()
        },
        ApiError::RemoveOld(_) => {
            "Some pictures or pins are not safe to remove yet. Nothing was removed. Sync this device, then try again."
                .to_owned()
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_api::{ApiError, PageGone, PinRefusal};

    use core::time::Duration;

    use super::{error_text, stay};

    #[test]
    fn a_long_toast_stays_longer_within_limits() {
        let secs = Duration::from_secs;
        assert_eq!(stay("Saved.", false), secs(4), "least");
        assert_eq!(stay("Moved to trash", true), secs(8), "least with a button");
        assert_eq!(stay(&"a".repeat(100), false), secs(6), "60 ms a character");
        assert_eq!(
            stay(&"é".repeat(100), false),
            secs(6),
            "characters, not bytes"
        );
        assert_eq!(stay(&"a".repeat(100), true), secs(8));
        assert_eq!(stay(&"a".repeat(200), true), secs(12));
        assert_eq!(stay(&"a".repeat(5_000), false), secs(20), "most");
    }

    #[test]
    fn a_refused_pin_says_what_to_do() {
        let full = error_text(&ApiError::Pin(PinRefusal::MapFull));
        assert!(full.contains("Remove one"), "{full}");
        let trashed = error_text(&ApiError::Pin(PinRefusal::PageUnavailable(
            PageGone::Trashed,
        )));
        assert!(trashed.contains("Restore"), "{trashed}");
    }

    #[test]
    fn details_stay_out_of_messages() {
        let secret = "Chapter one, where Maren";
        for error in [
            ApiError::Invalid(secret.to_owned()),
            ApiError::Storage(secret.to_owned()),
            ApiError::Sync(secret.to_owned()),
            ApiError::UnknownCall(secret.to_owned()),
        ] {
            assert!(!error_text(&error).contains(secret), "{error:?}");
        }
        assert!(
            error_text(&ApiError::Unsupported("no files".to_owned())).contains("no files"),
            "why"
        );
    }

    #[test]
    fn each_pin_refusal_has_its_own_text() {
        let cases = [
            (PinRefusal::MapFull, "200 pins"),
            (PinRefusal::OutsideImage, "outside the picture"),
            (PinRefusal::LabelTooLong, "80 characters"),
            (
                PinRefusal::PageUnavailable(PageGone::NotHere),
                "not on this device",
            ),
            (
                PinRefusal::PageUnavailable(PageGone::Trashed),
                "in the trash",
            ),
            (PinRefusal::PageUnavailable(PageGone::Purged), "was deleted"),
        ];
        let texts: Vec<String> = cases
            .iter()
            .map(|(refusal, _)| error_text(&ApiError::Pin(*refusal)))
            .collect();
        for ((_, words), text) in cases.iter().zip(&texts) {
            assert!(text.contains(words), "{text}");
        }
        let mut distinct = texts.clone();
        distinct.sort();
        distinct.dedup();
        assert_eq!(distinct.len(), texts.len(), "{texts:?}");
    }
}
