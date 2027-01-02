# wa-vault — encryption, keyslots, recovery phrase, file layout

Turns records into encrypted files and back. One random vault key encrypts every
object; the passphrase (Argon2id keyslot) and the 24-word recovery phrase both lead
to it. The byte format is the contract: [vault format](../../docs/architecture/vault-format.md).

## Map

| File | What lives there |
|---|---|
| `vault.rs` | `Vault`: the one public entry point (single `impl`, thin methods) |
| `vault/peek.rs` | `open_object`: decrypt bytes as a given object, no file touched |
| `vault/recover.rs` | header to keep or rebuild when unlocking with the phrase |
| `vault/device.rs` | device slots ([ADR 0023](../../docs/adr/0023-fingerprint-unlock.md)): `device_slot`, `header_stamp`, `unlock_with_device`; the vault key sealed under a `DeviceSecret`, bound to the header stamp (`Header::stamp`: key check + keyslots) |
| `format.rs` | `Format` (2, or 3 for a re-keyed vault): labels, magic; one folder layout ([ADR 0020](../../docs/adr/0020-passphrase-change-and-rekey.md)) |
| `vault/rekey.rs` | `rekey` (from format 2 or 3: new key and id, every object copied and compared, one `vault.json` write; `rekey_report` names what was damaged and left out), `open_previous` (an older generation, read-only), `moved_stub`, `moved_stub_of`, `moved_stub_onward` (a format 3 generation's stub, `"moved": "v3/<id>"`, ADR 0026), `recovery_phrase` |
| `header/join.rs` | format 3 slot removal: tombstones tagged by the vault key, `retire_all`, the keyed `join` behind `merge_header` and `rolled_back` (the sync guard), keyless `widened` |
| `header/v3.rs` | format 3 `predecessor`, `previous_keys` (older keys wrapped under the current one), the `Moved` stub (`onward_id`: the later generation it names) |
| `envelope.rs` | `ObjectKind`, envelope seal/open (magic from the key's format), address checks |
| `envelope/size.rs` | per-kind content caps and largest envelope (ADR 0027): checked before a read or a write |
| `vault/blob.rs` | write-once objects (`write_new_object`), the `writable` check of `write` (blobs refuse replacement); `empty_blob` (the one overwrite of a blob, for a purge: an empty envelope that still opens) |
| `padding.rs` | Padmé sizes, `MAX_PAYLOAD` |
| `header.rs` | `Header` (`vault.json`), `Profile`; unlock against `key_check` |
| `header/merge.rs` | `merge_headers` (keeps every passphrase), `same_vault` |
| `keyslot.rs` | passphrase keyslot wrap/unwrap, keyslot AAD |
| `kdf.rs` | `KdfParams`: floor, `calibrate`, `fast_insecure`, bounded Argon2id |
| `keys.rs` | vault key, HKDF subkeys, cipher, randomness |
| `recovery.rs` | `RecoveryPhrase` (BIP39 English; `recovery/english.txt` is the official list) |
| `layout.rs` | paths, listing (`<id>.wa` only), bounded reads |
| `survey.rs` | `has_objects`, `has_foreign_objects`, `named_vault`: told without a key |
| `hex.rs` | lowercase hex for `vault.json` |
| `fsx.rs` | atomic writes, `write_new` (never replaces; locks the folder, no hard link: Android forbids them; Windows cannot lock a folder, so there a hard link from a temp file of its own decides), `write_existing` (never creates folders), `write_existing_if` (looks again once the temp file is on disk, before the rename; so does `write_new`, in `fsx/new.rs`, whose lock falls back to one of the process on Android alone), `write_private` (0600/0700 on Unix; Windows relies on the per-user profile folder), renames retried on Windows while another program holds the file; `fsx/name.rs` `plain_name` (also no `:`, device names, trailing dots on Windows); **public API used by `wa-sync`: keep it stable** |
| `inbox.rs` | sealed inbox ([ADR 0030](../../docs/adr/0030-sealed-inbox.md)): `InboxKey` (public, sealing only), `open_inbox`; `WAS1` captures, X25519 + HKDF + XChaCha20-Poly1305 |
| `inbox/tests.rs` | inbox tests by subject in `inbox/tests/`: round trips and limits, tampering, what a stranger could forge, low-order keys, generations, the fixed vector, proptest |
| `vectors.rs` | fixed test vectors, listed in `docs/architecture/vault-test-vectors.md`; format 3 in `vectors/v3.rs` (`…-v3.md`); the sealed capture vector is in `inbox/tests/vector.rs` |
| `../vectors/*.py` | second implementation (Python, standard library) of the vectors and the golden format 3 fixtures; written from the documents, so never copy the Rust into it |
| `fuzzing.rs` | entry points for `fuzz/` (`open_envelope`, `parse_header`, `open_inbox`), compiled only with `--cfg fuzzing` |

## API in one breath

`Vault::create(dir, pass, profile, kdf) -> (Vault, RecoveryPhrase)`, `exists`,
`read_header` (profile before unlock), `unlock`, `recover`, `change_passphrase`,
`reread_header` (after sync replaced `vault.json`), `profile`, `vault_id`, `dir`, `write/read::<K>(kind, &Id<K>, …)` (there is no delete, see ADR 0012),
`list(kind) -> Vec<[u8; 16]>`, free fn `open_object(&Vault, kind, &Id<K>, sealed)`, `seal/open` for device-local secrets,
free fns `device_slot(&Vault)`, `header_stamp(dir)`, `unlock_with_device(dir, &DeviceSecret, sealed)` (fingerprint unlock),
`InboxKey::of(&vault)`, `to_bytes`, `from_bytes`, `seal(&id, payload)` (no vault needed), free fn `open_inbox(&vault, &id, sealed)` (also on a vault from `open_previous`), `INBOX_CONTENT_MAX`, `INBOX_SEALED_MAX`, `INBOX_KEY_LEN`,
`rekey(&old, new_dir, pass, kdf)`, `open_previous(&current, dir, old_id)`, `moved_stub(&old)`, `moved_stub_onward(&header, next)`, `seal_object`,
`Header::parse_in(bytes, format)`, `Header::follows`; `read_header` and `unlock` read both formats: callers check `format()`.
Decrypted bytes come back as `Zeroizing<Vec<u8>>`. Dropping a `Vault` is locking it.

## Rules

- Never `Debug`, log or put in an error: keys, passphrases, words, plaintext.
  `MasterKey`/`ObjectKey` have no `Debug`; `Vault` and `RecoveryPhrase` redact.
- Every write goes through `fsx::write_atomic`; every read is size-bounded. `create` writes
  `vault.json` with `write_new`, so of two racing creates exactly one wins.
- The profile is part of every subkey, so one changed by hand fits neither passphrase nor words.
- Formats 2 and 3 are read; others are refused before anything is written (`OldFormat`,
  `NewerFormat`, `is_other_format`); the stub of a moved vault is `Moved`, never a header.
  `create` still makes format 2; only `rekey` writes format 3, and never into a `v2/` folder.
- Tampering of any kind is `VaultError::Damaged` or `BadSecret`, never a panic.
- The floor (64 MiB, t = 3) is never lowered; `fast_insecure` is synthetic-only.
- **Any change to what is stored:** first read [ADR 0014](../../docs/adr/0014-vault-format-2.md)
  and [the guide](../../docs/guides/change-the-vault-format.md). Golden fixtures are only added
  (pinned in code; `cargo xtask fixtures` checks them against the commit that added them).
- Inbox: the inbox secret is an HKDF subkey of the vault key (format label, vault id, profile). A
  passphrase change or recovery keeps it; a re-key replaces it. `InboxKey` holds only the public
  half, so `seal` needs no vault, and no code path may write the secret to disk.
- Inbox bytes: the first 69 bytes (magic, profile, vault id, capture id, ephemeral key) are
  the AAD and the HKDF `info`. Changing any of them, or the padding rule, breaks every waiting
  capture: a change needs a new magic (`WAS2`), and `WAS1` must still open.
- Inbox refusals: a shared secret of zero (a low-order key, either side) is `Damaged`. Keep
  `was_contributory()` before any key use. A length above `INBOX_SEALED_MAX` is refused before
  it is read.
- Tests use synthetic vaults in temp dirs only. Never point this crate at real data.

## Commands

| Task | Command |
|---|---|
| Tests | `cargo test -p wa-vault --locked` |
| Second implementation | `python3 -B vectors/check_format3.py` (in `crates/vault`) |
| Fuzz build | `cargo +nightly fuzz build` (in `crates/vault`) |
| Fuzz run | `cargo +nightly fuzz run open_envelope -- -max_total_time=60` (or `parse_header`, `open_inbox`) |
| Check the fuzz crate without nightly | `RUSTFLAGS="--cfg fuzzing" cargo check --locked --bins` (in `crates/vault/fuzz`) |

`fuzz/` is its own workspace with its own `Cargo.lock`; it depends on `libfuzzer-sys` only.

## Known gaps

- `chacha20poly1305`, `argon2` and `hmac` run without their `zeroize` features, so
  their internal key copies are not wiped; argon2 runs without `parallel` (p = 4 is serial).
- No rollback detection per file (format 2 has no counters).
