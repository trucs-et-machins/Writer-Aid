//! The sealed inbox (ADR 0030): anyone holding the vault's public inbox key can seal a
//! capture; only the unlocked vault opens it.
//!
//! `"WAS1" | profile | vault id | capture id | ephemeral public key | ciphertext ‖ tag`; the
//! 69 header bytes are the AAD. A fresh X25519 key per capture gives the cipher key and
//! nonce through HKDF-SHA256, bound to the header and the recipient.

#[cfg(test)]
mod tests;

use chacha20poly1305::Tag;
use chacha20poly1305::aead::AeadInOut as _;
use hkdf::Hkdf;
use sha2::Sha256;
use wa_domain::Id;
use x25519_dalek::{PublicKey, SharedSecret, StaticSecret};
use zeroize::Zeroizing;

use crate::envelope;
use crate::error::VaultError;
use crate::header::{Header, Profile};
use crate::keys::{self, KEY_LEN};
use crate::padding::{self, LENGTH_PREFIX, MIN_PADDED};
use crate::vault::Vault;
use crate::vault::peek::inbox_secret;
use wa_domain::VaultId;

const MAGIC: &[u8; 4] = b"WAS1";
const KEY_MAGIC: &[u8; 4] = b"WAK1";
const INFO: &[u8] = b"writer-aid/inbox/1/seal";
const PREFIX_LEN: usize = 37;
const HEADER_LEN: usize = PREFIX_LEN + KEY_LEN;
const NONCE_LEN: usize = 24;
const TAG_LEN: usize = 16;

/// Largest payload of one sealed capture.
pub const INBOX_CONTENT_MAX: usize = 4 << 20;
/// Largest sealed capture: refuse a bigger file before reading it.
pub const INBOX_SEALED_MAX: usize =
    HEADER_LEN + INBOX_CONTENT_MAX + INBOX_CONTENT_MAX / 8 + TAG_LEN;
/// Length of [`InboxKey::to_bytes`].
pub const INBOX_KEY_LEN: usize = 53;

/// The public key of a vault's sealed inbox. Not a secret: it only seals.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InboxKey {
    /// Profile byte and vault id, bound into every capture.
    vault: [u8; 17],
    public: [u8; KEY_LEN],
}

impl InboxKey {
    /// The public inbox key of an open vault; the same at every unlock of one vault key.
    ///
    /// # Errors
    /// [`VaultError::Kdf`] if the key cannot be derived.
    pub fn of(vault: &Vault) -> Result<Self, VaultError> {
        let secret = StaticSecret::from(*inbox_secret(vault)?);
        Ok(Self {
            vault: binding(vault),
            public: PublicKey::from(&secret).to_bytes(),
        })
    }

    /// Whether this key was made for the vault `header` describes: same profile and vault id.
    pub fn is_for(&self, header: &Header) -> bool {
        self.vault == binding_of(header.profile(), header.vault_id())
    }

    /// The bytes to keep in a device-local file.
    pub fn to_bytes(&self) -> Vec<u8> {
        [KEY_MAGIC.as_slice(), &self.vault, &self.public].concat()
    }

    /// Reads [`InboxKey::to_bytes`] back.
    ///
    /// # Errors
    /// [`VaultError::Damaged`] for anything else.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, VaultError> {
        let rest = bytes.strip_prefix(KEY_MAGIC).ok_or(VaultError::Damaged)?;
        let (vault, public) = rest.split_first_chunk().ok_or(VaultError::Damaged)?;
        Ok(Self {
            vault: *vault,
            public: public.try_into().map_err(|_err| VaultError::Damaged)?,
        })
    }

    /// Seals `payload` as the capture `id`. What it returns can only be opened by the vault.
    ///
    /// # Errors
    /// [`VaultError::TooLarge`] above [`INBOX_CONTENT_MAX`]; [`VaultError::Random`] without
    /// randomness; [`VaultError::Damaged`] for a public key that is no real key.
    pub fn seal<K>(&self, id: &Id<K>, payload: &[u8]) -> Result<Vec<u8>, VaultError> {
        let ephemeral = Zeroizing::new(keys::random_bytes::<KEY_LEN>()?);
        self.seal_with(&ephemeral, id.as_bytes(), payload)
    }

    /// [`InboxKey::seal`] with a chosen ephemeral secret, for test vectors.
    fn seal_with(
        &self,
        ephemeral: &[u8; KEY_LEN],
        id: &[u8; 16],
        payload: &[u8],
    ) -> Result<Vec<u8>, VaultError> {
        if payload.len() > INBOX_CONTENT_MAX {
            return Err(VaultError::TooLarge);
        }
        let padded = padding::padded_len(payload.len()).ok_or(VaultError::TooLarge)?;
        let length = u32::try_from(payload.len()).map_err(|_err| VaultError::TooLarge)?;
        let secret = StaticSecret::from(*ephemeral);
        let mut header = [MAGIC.as_slice(), &self.vault, id].concat();
        header.extend_from_slice(PublicKey::from(&secret).as_bytes());
        let shared = secret.diffie_hellman(&PublicKey::from(self.public));
        let (key, nonce) = message_key(&shared, &header, &self.public)?;
        let mut body = Zeroizing::new(Vec::with_capacity(padded));
        body.extend_from_slice(&length.to_le_bytes());
        body.extend_from_slice(payload);
        body.resize(padded, 0);
        let tag = keys::cipher(&key)
            .encrypt_inout_detached((&nonce).into(), &header, body.as_mut_slice().into())
            .map_err(|_err| VaultError::TooLarge)?;
        Ok([header.as_slice(), &body, &tag].concat())
    }
}

/// Opens a capture sealed to `vault` as `id`.
///
/// It proves who can read the capture, not who wrote it: anyone with the public key can seal.
///
/// # Errors
/// [`VaultError::Damaged`] if it was altered, renamed, or sealed to another vault or key.
pub fn open_inbox<K>(
    vault: &Vault,
    id: &Id<K>,
    sealed: &[u8],
) -> Result<Zeroizing<Vec<u8>>, VaultError> {
    if sealed.len() > INBOX_SEALED_MAX {
        return Err(VaultError::Damaged);
    }
    let (header, rest) = sealed
        .split_first_chunk::<HEADER_LEN>()
        .ok_or(VaultError::Damaged)?;
    let (prefix, ephemeral) = header
        .split_first_chunk::<PREFIX_LEN>()
        .ok_or(VaultError::Damaged)?;
    let expected = [MAGIC.as_slice(), &binding(vault), id.as_bytes()].concat();
    let ephemeral: [u8; KEY_LEN] = ephemeral.try_into().map_err(|_err| VaultError::Damaged)?;
    let (body, tag) = rest
        .split_last_chunk::<TAG_LEN>()
        .ok_or(VaultError::Damaged)?;
    if prefix.as_slice() != expected || body.len() < MIN_PADDED.max(LENGTH_PREFIX) {
        return Err(VaultError::Damaged);
    }
    let secret = StaticSecret::from(*inbox_secret(vault)?);
    let public = PublicKey::from(&secret).to_bytes();
    let shared = secret.diffie_hellman(&PublicKey::from(ephemeral));
    let (key, nonce) = message_key(&shared, header, &public)?;
    let tag = <&Tag>::try_from(tag.as_slice()).map_err(|_err| VaultError::Damaged)?;
    let mut plain = Zeroizing::new(body.to_vec());
    keys::cipher(&key)
        .decrypt_inout_detached((&nonce).into(), header, plain.as_mut_slice().into(), tag)
        .map_err(|_err| VaultError::Damaged)?;
    envelope::unpad(&plain)
}

const fn binding(vault: &Vault) -> [u8; 17] {
    binding_of(vault.profile(), vault.vault_id())
}

/// The profile byte and vault id a key and a capture are bound to.
const fn binding_of(profile: Profile, vault_id: VaultId) -> [u8; 17] {
    let mut out = [profile.byte(); 17];
    if let Some((_, id)) = out.split_first_mut() {
        id.copy_from_slice(vault_id.as_bytes());
    }
    out
}

/// The one-time key and nonce of a capture; refuses a public key that adds no secret.
/// The cipher key and nonce of one capture.
type MessageKey = (Zeroizing<[u8; KEY_LEN]>, [u8; NONCE_LEN]);

fn message_key(
    shared: &SharedSecret,
    header: &[u8],
    recipient: &[u8; KEY_LEN],
) -> Result<MessageKey, VaultError> {
    if !shared.was_contributory() {
        return Err(VaultError::Damaged);
    }
    let kdf = Hkdf::<Sha256>::new(None, shared.as_bytes());
    let mut key = Zeroizing::new([0_u8; KEY_LEN]);
    let mut nonce = [0_u8; NONCE_LEN];
    kdf.expand_multi_info(&[INFO, b"/key", header, recipient], key.as_mut_slice())
        .map_err(|_err| VaultError::Kdf)?;
    kdf.expand_multi_info(&[INFO, b"/nonce", header, recipient], &mut nonce)
        .map_err(|_err| VaultError::Kdf)?;
    Ok((key, nonce))
}
