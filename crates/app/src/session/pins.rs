//! `pin.save` as the session answers it: the switch, then the first-pin device check, then the
//! workspace. Nothing is written before the check passes.

use wa_api::{ApiError, Call, PinSave, Request, decode_args};

use super::SessionManager;
use super::state;
use crate::attachments::first;
use crate::story_maps;

/// Answers `map.set_image` and `pin.save`; both are refused while the switch is off.
///
/// # Errors
/// `Unsupported` while the switch is off, then the errors of the call.
pub(crate) fn guarded(
    manager: &SessionManager,
    request: &Request,
) -> Result<serde_json::Value, ApiError> {
    if request.name == PinSave::NAME {
        return save(manager, request);
    }
    story_maps::refuse_while_off()?;
    state::file_or_workspace_call(manager, request)
}

/// Answers `pin.save`; refused while the switch is off.
///
/// # Errors
/// `Unsupported` while the switch is off, then the errors of [`save_checked`].
pub(crate) fn save(
    manager: &SessionManager,
    request: &Request,
) -> Result<serde_json::Value, ApiError> {
    let call: PinSave = decode_args(request)?;
    story_maps::refuse_while_off()?;
    save_checked(manager, &call, request)
}

/// The device check, then the workspace's `pin.save` for `request`.
///
/// # Errors
/// [`ApiError::OldDevices`] when the first pin is refused, [`ApiError::Locked`] with no open
/// vault, or the workspace's refusals.
pub(crate) fn save_checked(
    manager: &SessionManager,
    call: &PinSave,
    request: &Request,
) -> Result<serde_json::Value, ApiError> {
    first::admit(manager, call.anyway)?;
    let now = manager.clock.now();
    let mut inner = manager.lock();
    let open = inner.session.unlocked_mut().ok_or(ApiError::Locked)?;
    open.workspace.handle(request, now)
}
