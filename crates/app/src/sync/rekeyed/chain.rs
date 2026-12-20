//! The chain of stubs in `v3/` of a place, from `v3/vault.json` to the header of the vault
//! in use there (ADR 0026).

use wa_domain::VaultId;
use wa_sync::{FORMAT3_DIR, Remote, SyncError};
use wa_vault::{Format, HEADER_FILE, Header, Moved};

use super::generation;
use crate::error::AppError;

/// The bytes of the current header in `v3/` of a place, what they say, and whether it is
/// in its generation's own folder.
pub(crate) type Fetched = (Vec<u8>, Header, bool);

/// How many stubs a place may chain before its current header: generations, bounded.
pub(super) const HOPS: usize = 64;

/// Where the header of the generation `at` is: `v3/vault.json` for `None`.
fn path_of(at: Option<VaultId>) -> String {
    at.map_or_else(
        || format!("{FORMAT3_DIR}/{HEADER_FILE}"),
        |id| format!("{FORMAT3_DIR}/{}/{HEADER_FILE}", generation(id)),
    )
}

/// The vaults whose stubs the chain from `start` passed, and the header it ends on.
pub(super) type Walked = (Vec<VaultId>, Option<Fetched>);

/// Follows the stubs from the header place of `start` to a header.
pub(super) fn walk(remote: &mut dyn Remote, start: Option<VaultId>) -> Result<Walked, AppError> {
    let (mut at, mut moved) = (start, Vec::new());
    for _hop in 0..HOPS {
        let bytes = match remote.get(&path_of(at)) {
            Ok((bytes, _rev)) => bytes,
            Err(SyncError::NotFound(_)) => return Ok((moved, None)),
            Err(err) => return Err(err.into()),
        };
        if let Some(stub) = Moved::parse(&bytes) {
            moved.push(stub.vault_id());
            at = stub.onward_id();
            if at.is_none() {
                return Ok((moved, None));
            }
            continue;
        }
        let Ok(header) = Header::parse_in(&bytes, Format::V3) else {
            return Ok((moved, None));
        };
        let placed = at.is_none_or(|id| header.vault_id() == id);
        return Ok((moved, placed.then_some((bytes, header, at.is_some()))));
    }
    Ok((moved, None))
}

/// The current header in `v3/` of a place, if there is a readable one: `v3/vault.json`,
/// or the later generation its stubs lead to, `v3/<id>/vault.json`.
pub(crate) fn current(remote: &mut dyn Remote) -> Result<Option<Fetched>, AppError> {
    walk(remote, None).map(|(_moved, found)| found)
}

/// Whether the chain from the header place of `start` (`v3/vault.json` for `None`) reaches
/// the vault `vault`: it ends on its header, or passes its stub. `None` when the place shows
/// no readable chain at all.
pub(crate) fn leads_to(
    remote: &mut dyn Remote,
    start: Option<VaultId>,
    vault: VaultId,
) -> Result<Option<bool>, AppError> {
    let (moved, found) = walk(remote, start)?;
    if moved.contains(&vault) {
        return Ok(Some(true));
    }
    Ok(found.map(|(_bytes, header, _nested)| header.vault_id() == vault))
}
