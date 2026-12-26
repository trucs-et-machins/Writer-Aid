"""Format 3 as the documents describe it (docs/architecture/vault-format.md)."""

import hashlib
import struct

import chacha
from argon2id import argon2id, hkdf

PROFILES = {"real": 1, "synthetic": 2}
KINDS = {"pages": 1, "snapshots": 2, "devices": 3, "secret": 4, "relations": 5,
         "marks": 6, "attachments": 7, "blobs": 8, "pins": 9}
MAGIC = {2: b"WAV2", 3: b"WAV3"}
_ALPHABET = "0123456789abcdefghjkmnpqrstvwxyz"
_WORD_LIST_SHA256 = "2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda"


class Damaged(Exception):
    """An envelope or wrapped key that must be refused."""


def require(condition, what):
    """Stops the check when a rule of the documents does not hold."""
    if not condition:
        raise SystemExit(f"CHECK FAILED: {what}")


def id_bytes(text):
    """The 16 bytes of a 26-character id (Crockford base32, lower case)."""
    require(len(text) == 26 and all(c in _ALPHABET for c in text), f"id {text!r}")
    value = 0
    for char in text:
        value = value * 32 + _ALPHABET.index(char)
    return value.to_bytes(16, "big")


def words_to_key(words, word_list_path):
    """The vault key from 24 BIP39 English words."""
    raw = word_list_path.read_bytes()
    require(hashlib.sha256(raw).hexdigest() == _WORD_LIST_SHA256, "BIP39 word list hash")
    table = raw.decode("ascii").split()
    require(len(words) == 24, "24 words")
    value = 0
    for word in words:
        value = value * 2048 + table.index(word)
    key = (value >> 8).to_bytes(32, "big")
    require(hashlib.sha256(key).digest()[0] == value & 0xFF, "word checksum")
    return key


def subkey(key, vault_id, label, profile, version=3, tail=b""):
    """An HKDF subkey; `tail` follows the profile byte."""
    info = f"writer-aid/v{version}/{label}".encode() + bytes([profile])
    return hkdf(key, vault_id, info + tail)


def key_check(key, vault_id, profile, version=3):
    """The 16 bytes a header records to recognise its key."""
    check = subkey(key, vault_id, "check", profile, version)
    return hashlib.sha256(check).digest()[:16]


def objects_key(key, vault_id, profile, version=3):
    """The key of every envelope."""
    return subkey(key, vault_id, "objects", profile, version)


def keyslot_aad(vault_id, profile, version=3):
    """What a passphrase slot authenticates."""
    return f"writer-aid/v{version}/keyslot".encode() + vault_id + bytes([profile])


def passphrase_key(passphrase, kdf):
    """The key-encryption key of one slot."""
    require(kdf["algorithm"] == "argon2id" and kdf["version"] == 19, "kdf algorithm")
    lanes, passes, memory = kdf["lanes"], kdf["iterations"], kdf["memory_kib"]
    require(1 <= lanes <= 64 and 1 <= passes <= 64, "kdf costs")
    require(8 * lanes <= memory <= 2 * 1024 * 1024, "kdf memory")
    salt = bytes.fromhex(kdf["salt"])
    return argon2id(passphrase.encode(), salt, memory, passes, lanes)


def slot_id(slot):
    """The tombstone id of a keyslot."""
    both = bytes.fromhex(slot["nonce"]) + bytes.fromhex(slot["wrapped_key"])
    return hashlib.sha256(both).digest()[:16]


def retired_tag(key, vault_id, profile, ident):
    """The tag of a tombstone. The order of profile and id is not in the documents."""
    info = b"writer-aid/v3/retired" + ident + bytes([profile])
    return hkdf(key, vault_id, info, 16)


def padded_size(length):
    """The plaintext size for a payload of `length` bytes (Padme above 4096)."""
    total = 4 + length
    if total <= 4096:
        return 4096
    exponent = total.bit_length() - 1
    step = 1 << (exponent - exponent.bit_length())
    return (total + step - 1) // step * step


def seal_envelope(objects, kind, vault_id, object_id, nonce, payload, version=3):
    """A whole envelope: 61 header bytes, ciphertext, tag."""
    header = MAGIC[version] + bytes([kind]) + vault_id + object_id + nonce
    plain = struct.pack("<L", len(payload)) + payload
    plain += bytes(padded_size(len(payload)) - len(plain))
    return header + chacha.seal(objects, nonce, plain, header)


def open_envelope(objects, kind, vault_id, object_id, data, version=3):
    """The payload of an envelope, after every check the documents name."""
    if len(data) < 61 + 4096 + 16 or data[:4] != MAGIC[version] or data[4] != kind:
        raise Damaged("size, magic or kind")
    if data[5:21] != vault_id or data[21:37] != object_id:
        raise Damaged("vault id or object id")
    plain = chacha.open_sealed(objects, data[37:61], data[61:], data[:61])
    if plain is None:
        raise Damaged("tag")
    length = struct.unpack("<L", plain[:4])[0]
    if length > 64 << 20 or len(plain) != padded_size(length):
        raise Damaged("padded size")
    if any(plain[4 + length :]):
        raise Damaged("padding not zero")
    return plain[4 : 4 + length]


def unwrap(wrapping_key, nonce_hex, wrapped_hex, aad):
    """A wrapped 32-byte key, or None."""
    nonce, sealed = bytes.fromhex(nonce_hex), bytes.fromhex(wrapped_hex)
    return chacha.open_sealed(wrapping_key, nonce, sealed, aad)
