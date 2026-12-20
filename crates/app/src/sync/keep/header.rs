//! Sets a damaged `vault.json` aside in `local/conflicts/` before the remote header replaces it.
//!
//! The bytes are kept as they are: a header holds keyslots and no writing, and the live
//! `vault.json` is plain JSON on disk too. The name comes from their hash, so keeping the same
//! bytes again adds nothing. Sync never deletes the copy.

use wa_sync::{SyncError, content_hash};
use wa_vault::fsx;

use crate::paths::Paths;

/// Keeps `bytes` in `local/conflicts/` under a name made from their hash.
pub(crate) fn keep(paths: &Paths, bytes: &[u8]) -> Result<(), SyncError> {
    let file = paths
        .kept()
        .join(format!("vault-header-{}.json", content_hash(bytes)));
    fsx::write_atomic(&file, bytes).map_err(|err| SyncError::io(&file, err))?;
    log::warn!("sync set a damaged vault.json aside in local/conflicts");
    Ok(())
}
