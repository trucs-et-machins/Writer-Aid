//! The off switch of story maps. While [`PICTURES_ON`] is false, every call that would create
//! a picture or a pin is refused with `Unsupported`, before anything is written. Reading,
//! syncing, re-keying and removing always work.

use wa_api::ApiError;

/// Whether pictures and pins may be created. Off until the last milestone-C PR.
pub(crate) const PICTURES_ON: bool = false;

/// Refuses a call that creates a picture or a pin while the switch is off.
///
/// # Errors
/// [`ApiError::Unsupported`] while [`PICTURES_ON`] is false.
pub(crate) fn refuse_while_off() -> Result<(), ApiError> {
    gate(PICTURES_ON)
}

/// The check behind [`refuse_while_off`], with the switch as an argument.
fn gate(on: bool) -> Result<(), ApiError> {
    if on {
        Ok(())
    } else {
        Err(ApiError::Unsupported(
            "pictures and pins are not switched on in this build".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use wa_api::ApiError;

    use super::gate;

    #[test]
    fn a_creating_call_is_refused_while_the_switch_is_off() {
        assert!(matches!(gate(false), Err(ApiError::Unsupported(_))));
        assert_eq!(gate(true), Ok(()));
    }
}
