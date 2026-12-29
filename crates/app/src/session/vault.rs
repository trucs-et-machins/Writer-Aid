//! Vault lifecycle calls: create, unlock, recover, lock.
//!
//! Key derivation runs before taking the session lock; reading the vault and installing the
//! workspace happen under it, so a sync round never writes files the new workspace misses.

use std::sync::Arc;

use secrecy::SecretString;
use wa_api::{CreateVault, CreatedVault, RecoverVault, RemoteKind, UnlockVault};
use wa_vault::{RecoveryPhrase, Vault, VaultError};
use wa_workspace::Workspace;
use zeroize::Zeroizing;

use super::{Inner, Session, SessionManager, Unlocked, emit_session};
use crate::attachments::queue::{self, PurgeQueue};
use crate::error::AppError;
use crate::fence::Fence;
use crate::paths::Paths;
use crate::store::VaultStore;
use crate::sync;

/// `vault.create`: a new vault, seeded with the demo world (debug) or the starter pages.
///
/// One create at a time, and never during a join: it holds the round lock, so no remote can
/// be connected or synced meanwhile. `vault.json` is created exclusively too, so the
/// recovery words shown always belong to the vault on disk.
pub(crate) fn create(
    manager: &SessionManager,
    call: CreateVault,
) -> Result<CreatedVault, AppError> {
    let passphrase = strong(call.passphrase)?;
    let _creating = manager.creating();
    sync::refuse_create(manager)?;
    let _rounds = manager.rounds();
    sync::refuse_create(manager)?;
    sync::forget_join(&manager.paths)?;
    let dir = manager.paths.vault();
    let kdf = manager.fence.kdf()?;
    let (vault, phrase) = Vault::create(&dir, &passphrase, manager.fence.profile(), kdf)?;
    let recovery_phrase = phrase.words().split(' ').map(str::to_owned).collect();
    let vault = Arc::new(vault);
    let seeded = seed(manager, &vault)?;
    open(manager, vault, seeded)?;
    log::info!("vault created");
    Ok(CreatedVault { recovery_phrase })
}

/// `vault.unlock`: opens the vault with its passphrase. Already unlocked is fine.
pub(crate) fn unlock(manager: &SessionManager, call: UnlockVault) -> Result<(), AppError> {
    if manager.lock().session.unlocked_mut().is_some() {
        return Ok(());
    }
    let passphrase = SecretString::from(call.passphrase);
    let followed = {
        let _nothing_sealed_meanwhile = manager.lock();
        super::follow::unlock(&manager.paths, manager.fence, &passphrase)?
    };
    if let Some(vault) = followed {
        return open(manager, Arc::new(vault), 0);
    }
    let dir = manager.paths.vault();
    manager
        .fence
        .check(sync::rekeyed::local_header(&manager.paths)?.profile())?;
    let vault = Vault::unlock(&dir, &passphrase)?;
    open(manager, Arc::new(vault), 0)
}

/// Makes a vault opened some other way (fingerprint unlock) the session.
pub(crate) fn open_vault(manager: &SessionManager, vault: Vault) -> Result<(), AppError> {
    open(manager, Arc::new(vault), 0)
}

/// `vault.recover`: opens the vault with the 24 words and sets a new passphrase.
///
/// It holds the session lock while it reads and replaces `vault.json`, as a sync round
/// does, so neither can undo the other's header.
pub(crate) fn recover(manager: &SessionManager, call: RecoverVault) -> Result<(), AppError> {
    let passphrase = strong(call.new_passphrase)?;
    let list = Zeroizing::new(call.phrase);
    let words = Zeroizing::new(list.join(" "));
    let phrase = RecoveryPhrase::parse(&words)?;
    let dir = manager.paths.vault();
    let kdf = manager.fence.kdf()?;
    let inner = manager.lock();
    match sync::rekeyed::local_header(&manager.paths) {
        Ok(header) => manager.fence.check(header.profile())?,
        Err(VaultError::NotFound | VaultError::BadHeader) if manager.fence == Fence::Dev => {
            return Err(AppError::unsupported(
                "development builds only recover synthetic vaults with a readable header",
            ));
        },
        Err(VaultError::NotFound | VaultError::BadHeader) => {},
        Err(other) => return Err(other.into()),
    }
    let vault = Vault::recover(&dir, &phrase, &passphrase, kdf)?;
    drop(inner);
    crate::biometric::remove(&manager.paths)?;
    log::info!("vault recovered with the recovery phrase");
    open(manager, Arc::new(vault), 0)
}

/// `vault.lock`, auto-lock and app exit: drops the keys and tells the UI.
pub(crate) fn lock_now(manager: &SessionManager) {
    let locked = lock_inner(&mut manager.lock(), &manager.paths);
    if locked {
        emit_session(manager);
    }
}

/// Drops the open vault, wiping its keys; true if it was open. What a generation that lost to
/// another re-key wrote is set aside first, while its key is still here.
pub(crate) fn lock_inner(inner: &mut Inner, paths: &Paths) -> bool {
    super::follow::stash_open(inner, paths);
    let Session::Unlocked(unlocked) = &inner.session else {
        return false;
    };
    if let Some(login) = &inner.nextcloud {
        login.seal(unlocked.vault());
    }
    inner.sync.pending_locked = unlocked.workspace.store().pending();
    inner.session = Session::Locked;
    if inner.token_sealed {
        inner.token = None;
    }
    inner.live = None;
    inner.background = None;
    if let Some(obey) = inner.obey.take() {
        inner.owed = Some(obey.order);
    }
    inner.locks = inner.locks.wrapping_add(1);
    log::info!("vault locked");
    true
}

/// Writes the first pages of a new vault; returns how many files that wrote.
fn seed(manager: &SessionManager, vault: &Arc<Vault>) -> Result<u32, AppError> {
    let store = VaultStore::new(Arc::clone(vault), 0);
    let now = manager.clock.now();
    let seeded = if manager.fence.seeds_demo() {
        Workspace::demo(store, now)?
    } else {
        let device = manager.lock().device.clone();
        Workspace::create_new(device.id, device.name, store, now)?
    };
    Ok(seeded.store().pending())
}

/// Reads `vault` and makes it the session; `extra` counts writes not synced yet.
pub(crate) fn open(
    manager: &SessionManager,
    vault: Arc<Vault>,
    extra: u32,
) -> Result<(), AppError> {
    ready(manager, &vault)?;
    install(manager, &mut manager.lock(), vault, extra)?;
    log::info!("vault unlocked");
    emit_session(manager);
    Ok(())
}

/// [`open`] for the vault a re-key made, begun when `since` locks had passed. If the session was
/// locked meanwhile it stays locked: the passphrase given before that lock no longer counts.
pub(crate) fn replace_open(
    manager: &SessionManager,
    vault: Arc<Vault>,
    since: u64,
) -> Result<(), AppError> {
    ready(manager, &vault)?;
    let mut inner = manager.lock();
    let open = matches!(inner.session, Session::Unlocked(_));
    if !open && inner.locks != since {
        log::info!("locked meanwhile: the new vault waits for an unlock");
        return Ok(());
    }
    install(manager, &mut inner, vault, 0)
}

/// What comes before a vault is opened, without the session lock.
fn ready(manager: &SessionManager, vault: &Vault) -> Result<(), AppError> {
    manager.fence.check(vault.profile())?;
    if let Err(err) = sync::forget_join(&manager.paths) {
        log::warn!("the join marker could not be removed: {err}");
    }
    Ok(())
}

fn install(
    manager: &SessionManager,
    inner: &mut Inner,
    vault: Arc<Vault>,
    extra: u32,
) -> Result<(), AppError> {
    let pending = inner.sync.pending_locked.saturating_add(extra);
    let mut unlocked = Unlocked::load(vault, &inner.device, pending)?;
    unlocked.purges = PurgeQueue::load(manager.paths.local().join(queue::FILE));
    if matches!(inner.session, Session::Unlocked(_)) {
        // An open vault is replaced (recovery): that is a change of session, as a lock is.
        inner.locks = inner.locks.wrapping_add(1);
    }
    inner.session = Session::Unlocked(Box::new(unlocked));
    inner.activity = manager.clock.now();
    inner.background = None;
    if inner.remote.kind == RemoteKind::None {
        super::import_stale(inner, &manager.paths, manager.clock.now());
    }
    sync::import_kept(inner, &manager.paths, manager.clock.now());
    sync::attach_token(manager, inner);
    if inner.remote.kind == RemoteKind::None {
        super::picture_purge::retry(inner, &manager.paths, manager.clock.now());
    }
    crate::cuts::open(inner, &manager.paths, manager.clock.now());
    crate::sealed::drain::after_unlock(inner, &manager.paths, manager.clock.now());
    crate::shared::file_held(inner, &manager.paths, manager.clock.now());
    super::follow::stash_open(inner, &manager.paths);
    Ok(())
}

/// The passphrase as a secret, if it has at least 4 words or 16 characters.
pub(crate) fn strong(passphrase: String) -> Result<SecretString, AppError> {
    let enough = passphrase.split_whitespace().count() >= 4 || passphrase.chars().count() >= 16;
    let secret = SecretString::from(passphrase);
    if enough {
        Ok(secret)
    } else {
        Err(AppError::invalid(
            "a passphrase needs at least 4 words or 16 characters",
        ))
    }
}
