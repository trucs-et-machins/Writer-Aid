//! The `?import=` preview of the dialog's states, for the demo and the screenshots. A name
//! maps to one step; a refusal name also makes the demo's import refuse in that way.

use wa_api::{PictureProgress, PictureRefusal};

use super::step::Step;
use super::words;
use crate::screens::older_devices::preview_devices;

/// The token a previewed older-devices question holds, so "Add the picture anyway" can go on.
pub const PREVIEW_TOKEN: &str = "preview-pick";

/// How far the import of `?import=progress` is.
const PREVIEW_PERCENT: u8 = 45;

/// The preview name in the address (`?import=name`), if the demo has one.
#[cfg(feature = "demo")]
pub fn asked_name() -> Option<String> {
    let search = crate::start::search();
    crate::start::pairs(&search)
        .find(|(key, _value)| *key == "import")
        .map(|(_key, value)| value.to_owned())
}

/// The preview name in the address; the app has no previews.
#[cfg(not(feature = "demo"))]
pub const fn asked_name() -> Option<String> {
    None
}

/// The step a preview shows at once, if the address asks for one.
pub fn asked() -> Option<Step> {
    let name = asked_name()?;
    step_named(&name)
}

/// The fixed progress `?import=progress` shows; the app has none.
pub fn asked_progress() -> Option<PictureProgress> {
    (asked_name()? == "progress").then(|| PictureProgress {
        token: PREVIEW_TOKEN.to_owned(),
        percent: PREVIEW_PERCENT,
    })
}

/// The step a preview name stands for.
pub fn step_named(name: &str) -> Option<Step> {
    match name {
        "ask" => Some(Step::Ask),
        "busy" | "progress" => Some(Step::Preparing),
        "gone" => Some(Step::Gone),
        "older" => Some(Step::Older(preview_devices())),
        "failed" => Some(Step::Failed(words::FAILED)),
        other => refusal_named(other).map(Step::Refused),
    }
}

/// The refusal a preview name stands for.
pub fn refusal_named(name: &str) -> Option<PictureRefusal> {
    match name {
        "toobig" => Some(PictureRefusal::TooBig),
        "notapicture" => Some(PictureRefusal::NotAPicture),
        "svg" => Some(PictureRefusal::Svg),
        "animated" => Some(PictureRefusal::Animated),
        "cmyk" => Some(PictureRefusal::Cmyk),
        "toolarge" => Some(PictureRefusal::TooLargeDecoded),
        "transparent" => Some(PictureRefusal::TransparentTooBig),
        "unreadable" => Some(PictureRefusal::Unreadable),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use wa_api::PictureRefusal;

    use super::{refusal_named, step_named};
    use crate::screens::map::import::step::Step;

    #[test]
    fn every_preview_name_has_one_state() {
        assert_eq!(step_named("busy"), Some(Step::Preparing));
        assert_eq!(step_named("progress"), Some(Step::Preparing));
        assert_eq!(
            step_named("toobig"),
            Some(Step::Refused(PictureRefusal::TooBig))
        );
        assert!(matches!(step_named("older"), Some(Step::Older(devices)) if !devices.is_empty()));
        assert_eq!(step_named("nothing"), None);
        assert_eq!(
            refusal_named("transparent"),
            Some(PictureRefusal::TransparentTooBig)
        );
    }
}
