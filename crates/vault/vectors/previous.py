"""`previous_keys`: older vault keys wrapped in a format 3 header.

NOT independent: the documents do not say how these are wrapped. The wrapping key and
the associated data below were learned from the Rust (`keys.rs`, `header/v3.rs`).
"""

import struct

import chacha
import format3 as f3


def wrap_key(current, vault_id, profile):
    """The HKDF subkey of the current vault key that wraps older keys."""
    return f3.subkey(current, vault_id, "previous-keys", profile)


def aad(version, older_id, older_check):
    """What one wrapped older key authenticates."""
    return (b"writer-aid/v3/previous-key" + struct.pack("<L", version)
            + older_id + older_check)


def unwrap_all(header, current, report):
    """Every older key, each checked against its own `key_check`."""
    vault_id, profile = f3.id_bytes(header["vault_id"]), f3.PROFILES[header["profile"]]
    wrapping = wrap_key(current, vault_id, profile)
    older = []
    for entry in header.get("previous_keys", []):
        older_id, check = f3.id_bytes(entry["vault_id"]), bytes.fromhex(entry["key_check"])
        bound = aad(entry["format"], older_id, check)
        key = f3.unwrap(wrapping, entry["nonce"], entry["wrapped_key"], bound)
        f3.require(key is not None, "previous key unwraps")
        f3.require(f3.key_check(key, older_id, profile, entry["format"]) == check,
                   "previous key_check")
        report.done("previous key unwrapped (rule learned from the Rust)")
        nonce = bytes.fromhex(entry["nonce"])
        changed = bytearray(chacha.seal(wrapping, nonce, key, bound))
        f3.require(changed.hex() == entry["wrapped_key"], "previous key re-wraps")
        changed[0] ^= 1
        f3.require(f3.unwrap(wrapping, entry["nonce"], changed.hex(), bound) is None,
                   "changed previous key refused")
        older.append(dict(entry, key=key, profile=profile))
    return older
