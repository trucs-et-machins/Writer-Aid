# Vault test vectors

Fixed values for the byte format. The code checks them in `crates/vault/src/vectors.rs`; they are
reproduced independently for kinds 7 and 8 (see the method below). Format: [vault format](vault-format.md).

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

The values were checked once with a separate implementation that is not in the repository. To repeat the check:

- Subkey: HChaCha20 over the first 16 nonce bytes (the 24-byte nonce), with the object key.
- Seal: ChaCha20-Poly1305 with the subkey, a 12-byte nonce of 4 zero bytes followed by the last 8 nonce bytes, and the associated data = the 61 header bytes.
- Plaintext: the 4-byte little-endian payload length, the payload, then zero bytes up to 4096.
- Output: the 61 header bytes, the ciphertext, and the 16-byte tag.
