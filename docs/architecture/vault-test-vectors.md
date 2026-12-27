# Vault test vectors

Fixed values for the byte format. The code checks them in `crates/vault/src/vectors.rs` and
`crates/vault/src/inbox/tests/vector.rs`. Format: [vault format](vault-format.md); format 3
values: [vault test vectors, format 3](vault-test-vectors-v3.md).

## Test vectors

Vault key `000102…1f` (bytes 0 to 31), vault id `aa` × 16, passphrase
`correct horse battery staple`, Argon2id m = 256, t = 1, p = 1, salt `11` × 16,
keyslot nonce `22` × 24, page id `bb` × 16, envelope nonce `33` × 24,
payload `Call me Ishmael.` (16 bytes).

| Value | Hex or text |
|---|---|
| objects key | `6af2d1d4a2db75445d22172564f38ba66693215b935ebc48c6dd7f3ee7e6ddde` |
| `key_check` | `80f5838a5cc683cd67242ded09f765f5` |
| KEK | `815e1dac74263b3a086d0000d620265888a2df906204a2ba9bb53a522813adff` |
| `wrapped_key` | `973c3cb1…8ec72c72` (full value in the header above) |
| envelope bytes 0–60 | `57415632 01` ‖ `aa` × 16 ‖ `bb` × 16 ‖ `33` × 24 |
| envelope length | 4173 = 61 + 4096 + 16 |
| tag (last 16 bytes) | `74b480c12432133735bfd744829e48d8` |
| SHA-256 of envelope | `14efd58fe1c57b107a44d3fcbd15f2d2d4fa7e77c8858362325c4023a5125443` |
| recovery words | abandon amount liar amount expire adjust cage candy arch gather drum bullet absurd math era live bid rhythm alien crouch range attend journey unaware |

## Kinds 7 and 8

The same vault key, vault id `aa` × 16, payload `Call me Ishmael.`, and envelope nonce `44` × 24
(page vectors above use `33`). Only the kind byte and the object id change.

| Value | Attachment (kind 7, object `cc` × 16) | Blob (kind 8, object `dd` × 16) |
|---|---|---|
| envelope bytes 0–60 | `57415632 07` ‖ `aa` × 16 ‖ `cc` × 16 ‖ `44` × 24 | `57415632 08` ‖ `aa` × 16 ‖ `dd` × 16 ‖ `44` × 24 |
| envelope length | 4173 | 4173 |
| tag (last 16 bytes) | `aa2d385403c550748d7d3f1e412285c4` | `f1f5c0d63f86bf6349205b1b7c96034e` |
| SHA-256 of envelope | `f9431af011b85c4a31d05b8070bf6e3333a85a7bd1426cd86285cf6fadad520e` | `6495f9df05f93dc66299c52c4c96e2680f32fcfcb3d4d02a834f05066127ce57` |

Both are checked in `crates/vault/src/vectors.rs`. Opening either as a page fails.

A [second implementation](vault-test-vectors-v3.md#the-second-implementation) computes these and
the page values again (`python3 -B crates/vault/vectors/check_format3.py`). Its method:

- Subkey: HChaCha20 over the first 16 nonce bytes (the 24-byte nonce), with the object key.
- Seal: ChaCha20-Poly1305 with the subkey, a 12-byte nonce of 4 zero bytes followed by the last 8 nonce bytes, and the associated data = the 61 header bytes.
- Plaintext: the 4-byte little-endian payload length, the payload, then zero bytes up to 4096.
- Output: the 61 header bytes, the ciphertext, and the 16-byte tag.

## Sealed capture (ADR 0030)

Vault key `00 01 … 1f`, vault id `aa` × 16, synthetic profile (byte 2), format 2, ephemeral secret
`55` × 32, capture id `bb` × 16, payload `Call me Ishmael.` (16 bytes). Checked in
`crates/vault/src/inbox/tests/vector.rs`.

| Value | Hex or text |
|---|---|
| recipient public key | `7577b87488462a447f161816509c8ef7cd7600de36533e20f49cf4a9123f4c54` |
| capture bytes 0–68 | `57415331 02` ‖ `aa` × 16 ‖ `bb` × 16 ‖ `38ab664bd86f77d7e66bdd9ae0792913a94fd8b33a1260027e4b46c1f4884c67` |
| capture length | 4181 = 69 + 4096 + 16 |
| tag (last 16 bytes) | `d6b65dba63fbcd45acb17076b829cbb2` |
| SHA-256 of capture | `42ddb1eb7d03c818e299af240833de9589ce7840e285756025c469dcee2aff55` |

Method (from ADR 0030 and the format document):

- Inbox secret: HKDF-SHA256 with ikm = vault key, salt = vault id, info = `writer-aid/v2/inbox` ‖ `02`; the public key is its X25519 point.
- Shared secret: X25519(ephemeral secret, recipient public key). It must not be all zero.
- Key and nonce: HKDF-SHA256 with ikm = shared secret and no salt; info = `writer-aid/inbox/1/seal/key` (32 bytes) or `/nonce` (24 bytes), each followed by the 69 header bytes and the recipient public key.
- Plaintext: the 4-byte little-endian length (16), the payload, zeros up to 4096.
- Seal: XChaCha20-Poly1305 (HChaCha20 over the first 16 nonce bytes, then ChaCha20-Poly1305 with 4 zero bytes and the last 8 nonce bytes) with the 69 header bytes as associated data. Output: header ‖ ciphertext ‖ tag.

The Rust output equals a separate Python implementation written from the ADR text, using the `cryptography` package for X25519, HKDF and ChaCha20-Poly1305, with HChaCha20 written out (it matches the draft's HChaCha20 test vector). Both sides give the same length, tag and SHA-256, so the whole capture matches.
