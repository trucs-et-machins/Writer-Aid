# Vault test vectors, format 3

Format 3 is format 2 with `v3` labels and magic `WAV3` ([vault format](vault-format.md),
[ADR 0020](../adr/0020-passphrase-change-and-rekey.md)). Format 2 values:
[vault test vectors](vault-test-vectors.md). Checked in `crates/vault/src/vectors/v3.rs` and by
the second implementation below.

## Inputs

Those of format 2: vault key `00 01 … 1f`, vault id `aa` × 16, synthetic profile (byte 2),
passphrase `correct horse battery staple`, Argon2id m = 256, t = 1, p = 1, salt `11` × 16,
keyslot nonce `22` × 24, payload `Call me Ishmael.`.

## Keys and slot

| Value | Hex |
|---|---|
| objects key | `2eb02884be6140ceb2cc3af5238b31ceaa38b25c6759d76f5d1155776d0b2854` |
| `key_check` | `cad2f2ce852260d5db3cf161bf9610c4` |
| KEK (as in format 2) | `815e1dac74263b3a086d0000d620265888a2df906204a2ba9bb53a522813adff` |
| `wrapped_key` | `973c3cb1f852276cc19a02bbd4fc35c0542a810c2935c5a7d3019fb91d6894238b8f6fc2eda1cac8ec141de1ccadb079` |

## Envelopes

4173 bytes each. Header: `57415633` ‖ kind ‖ `aa` × 16 ‖ object id ‖ nonce.

| Kind | Object, nonce | Tag | SHA-256 of envelope |
|---|---|---|---|
| 1 page | `bb` × 16, `33` × 24 | `263253c4bb22f31c68588f260905a553` | `0e08a9767584c276f1e5c95818bcd8937d19005dbed10b6e22a4fbe3caae2e4d` |
| 7 image metadata | `cc` × 16, `44` × 24 | `1c3d755f87ee7157d01d1977a159c5b9` | `f1e25287a8c089a5d575712010697d69e732d1f9a973795329988620690bdcd1` |
| 8 image blob | `dd` × 16, `44` × 24 | `20232a4e858b3df7a70e6b2931d0b92c` | `3929aeed46a4080d27a031f6fe767e3e6868241ec5374164e891ed4147b87af0` |
| 9 map pin | `ee` × 16, `44` × 24 | `2409df3c832809977fffbcdbc046ae9f` | `16857674a99245a3b763a976e672aee766282f1e4a764298207c648296c872ba` |

## Retired slot

The slot above. Id: first 16 bytes of SHA-256(nonce ‖ wrapped key). Tag: HKDF-SHA256(ikm =
vault key, salt = vault id, info = `writer-aid/v3/retired` ‖ id ‖ profile byte), 16 bytes.

| Value | Hex |
|---|---|
| retired id | `9ae81c503b529b2256b8759eddb8fef2` |
| retired tag | `76177c467730bf31ee7f36279b11316c` |

## A wrapped older key (`previous_keys`)

Older vault: format 2, key `20 21 … 3f`, vault id `99` × 16 (`4sk6csk6csk6csk6csk6csk6cs`),
nonce `55` × 24. Wrapping key: HKDF-SHA256(ikm = current vault key, salt = current vault id,
info = `writer-aid/v3/previous-keys` ‖ profile byte). XChaCha20-Poly1305 of the older key, AAD =
`writer-aid/v3/previous-key` ‖ older format (u32 little-endian) ‖ older vault id ‖ older
`key_check`. The older `key_check` uses the older format's labels and the current profile.

| Value | Hex |
|---|---|
| older key_check | `d4c064848453a680bb917c8f54f8d3b3` |
| previous wrap key | `fd3d006deefcb38a031b72445262116599c5f29332a195410c56503a7886d7e3` |
| previous wrapped_key | `185cbcacd98c76e2ecff4cc7c899fdb10d8a138e1b52cfe35dfa4c13a88084442c7b9c1b6cd4453cd88591d88c58f699` |

The app picks this nonce at random; the Rust test checks the value by unwrapping it.

## The second implementation

```sh
python3 -B crates/vault/vectors/check_format3.py
```

Python 3, standard library only; HChaCha20, ChaCha20-Poly1305, Poly1305, Argon2id and HKDF are
written out and first pass their published vectors. It takes a few seconds and writes nothing. It

- computes the values of both vector documents and fails if one is not written there
  (not the sealed capture of ADR 0030);
- opens the golden fixtures `format-3-a`, `format-3-b` and `format-2-moved`, read only, from
  each passphrase and the 24 words: slots, `key_check`, tombstone tags, older keys, stubs, every
  envelope, the sealed secret, records against `expected.json`, and changed bytes refused.

**How independent it is.** It was written from the documents before any crypto source was
read, with these exceptions, so it cannot catch a slip in them:

- the `previous_keys` wrap (keys, labels, AAD) was learned from the Rust;
- the order `id ‖ profile byte` in the tombstone tag was found by trying orders on fixture bytes;
- the BIP39 word list is the app's file, accepted only with the published SHA-256.

No fixture holds an image or pin record, so kinds 7 to 9 are checked by the fixed values only.
