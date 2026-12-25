//! The device check for the first picture or pin of a vault (ADR 0027). Whether a picture
//! exists is read from the open vault; the writer's "import anyway" choice is kept per vault
//! id in this device's settings, never in the vault.

use wa_api::{ApiError, OldDevice, Settings};
use wa_domain::{Id, PinRecord, VaultId};
use wa_vault::{ObjectKind, Vault, read_stored};

use super::gate::{self, DeviceBuild, Passed};
use super::records::Records;
use crate::error::AppError;
use crate::files;
use crate::load;
use crate::session::{Inner, SessionManager, Unlocked};

/// Whether the vault already holds a live picture or a live pin. A pin file that does not read
/// does not count, so an unreadable vault asks the writer.
pub(crate) fn picture_here(vault: &Vault, records: &Records) -> bool {
    records.has_live() || live_pin(vault)
}

/// Whether any pin file of `vault` reads as a live pin.
fn live_pin(vault: &Vault) -> bool {
    let Ok(ids) = vault.list(ObjectKind::Pin) else {
        return false;
    };
    ids.iter().any(|id| {
        let Ok(Some(plain)) = read_stored(vault, ObjectKind::Pin, &Id::<()>::from_bytes(*id))
        else {
            return false;
        };
        matches!(
            load::parse::<PinRecord>(&plain),
            Some((PinRecord::Live(_), _))
        )
    })
}

/// Whether `vault` has the writer's "import anyway" choice on this device.
pub(crate) fn remembered(settings: &Settings, vault: VaultId) -> bool {
    settings.import_anyway.contains(&vault)
}

/// The device check for a picture into the open vault. `anyway` is the call's own choice, or
/// the remembered one; the check passes at once once a picture or pin exists.
///
/// # Errors
/// [`ApiError::OldDevices`] when the first picture would go past an older device.
pub(super) fn check_open(open: &mut Unlocked, anyway: bool) -> Result<Passed, AppError> {
    if picture_here(open.vault(), &open.images) {
        return Ok(Passed::Clear);
    }
    let listed: Vec<DeviceBuild> = open
        .workspace
        .devices()
        .list()
        .devices
        .into_iter()
        .filter(|row| !row.this_device)
        .map(|row| DeviceBuild {
            name: row.name,
            build: row.build,
        })
        .collect();
    gate::check(&listed, anyway).map_err(|old| {
        AppError::Api(ApiError::OldDevices {
            devices: old
                .into_iter()
                .map(|device| OldDevice {
                    name: device.name,
                    build: device.build,
                })
                .collect(),
        })
    })
}

/// The id of the open vault; `Locked` when none is open.
pub(crate) fn vault_id(inner: &mut Inner) -> Result<VaultId, AppError> {
    inner
        .session
        .unlocked_mut()
        .map(|open| open.vault().vault_id())
        .ok_or(AppError::Api(ApiError::Locked))
}

/// The device check for one first picture or pin, the step `image.import`, `pin.save` and an
/// import with pins run before they write. `anyway` passes the check; a choice that passes a refusal is kept
/// for this vault on this device. Nothing is written to the vault, so a refusal leaves the
/// caller's token or draft as it was. A settings write that fails is logged and the check
/// still passes.
///
/// # Errors
/// [`ApiError::OldDevices`] when refused, [`ApiError::Locked`] with no open vault.
pub(crate) fn admit(manager: &SessionManager, anyway: bool) -> Result<(), AppError> {
    let mut inner = manager.lock();
    let vault = vault_id(&mut inner)?;
    let already = remembered(&inner.settings, vault);
    let open = inner
        .session
        .unlocked_mut()
        .ok_or(AppError::Api(ApiError::Locked))?;
    let passed = check_open(open, anyway || already)?;
    if passed != Passed::Clear && !already {
        remember(manager, &mut inner, vault);
    }
    Ok(())
}

/// Keeps the writer's "import anyway" choice for `vault` on this device as soon as the writer
/// goes on with `anyway`, also when the picture is then refused or the write fails. A settings
/// write that fails is logged.
pub(crate) fn remember(manager: &SessionManager, inner: &mut Inner, vault: VaultId) {
    let mut next = inner.settings.clone();
    next.import_anyway.push(vault);
    match files::write_json(&manager.paths.settings(), &next) {
        Ok(()) => inner.settings = next,
        Err(err) => log::warn!("the import-anyway choice could not be saved: {err}"),
    }
}

#[cfg(test)]
mod tests {
    use wa_api::Settings;
    use wa_domain::VaultId;

    use super::remembered;

    #[test]
    fn the_choice_is_kept_per_vault_id() {
        let mine = VaultId::from_bytes([1; 16]);
        let other = VaultId::from_bytes([2; 16]);
        let settings = Settings {
            import_anyway: vec![mine],
            ..Settings::default()
        };
        assert!(remembered(&settings, mine));
        assert!(!remembered(&settings, other));
    }
}
