"""The fixed values of the vault test vector documents, computed here."""

import hashlib

import format3 as f3
import previous

KEY, VAULT = bytes(range(32)), b"\xaa" * 16
OLDER_KEY, OLDER_VAULT = bytes(range(32, 64)), b"\x99" * 16
PASSPHRASE = "correct horse battery staple"
PAYLOAD = b"Call me Ishmael."
KDF = {"algorithm": "argon2id", "version": 19, "memory_kib": 256, "iterations": 1,
       "lanes": 1, "salt": "11" * 16}
OBJECTS = (("page", 1, 0xBB, 0x33), ("attachment", 7, 0xCC, 0x44),
           ("blob", 8, 0xDD, 0x44), ("pin", 9, 0xEE, 0x44))


def envelope(version, kind, object_byte, nonce_byte):
    """The tag and SHA-256 of one fixed envelope."""
    objects = f3.objects_key(KEY, VAULT, 2, version)
    sealed = f3.seal_envelope(objects, kind, VAULT, bytes([object_byte]) * 16,
                              bytes([nonce_byte]) * 24, PAYLOAD, version)
    f3.require(len(sealed) == 4173, "envelope length")
    return sealed[-16:].hex(), hashlib.sha256(sealed).hexdigest()


def values(version):
    """Every value of one format, by name."""
    kek = f3.passphrase_key(PASSPHRASE, KDF)
    wrapped = f3.chacha.seal(kek, b"\x22" * 24, KEY, f3.keyslot_aad(VAULT, 2, version))
    out = {"objects key": f3.objects_key(KEY, VAULT, 2, version).hex(),
           "key_check": f3.key_check(KEY, VAULT, 2, version).hex(),
           "KEK": kek.hex(), "wrapped_key": wrapped.hex()}
    for name, kind, object_byte, nonce_byte in OBJECTS:
        tag, digest = envelope(version, kind, object_byte, nonce_byte)
        out[f"{name} tag"], out[f"{name} SHA-256"] = tag, digest
    if version == 3:
        out.update(header_values(wrapped.hex()))
    return out


def header_values(wrapped):
    """A tombstone of the slot above, and one wrapped older key."""
    ident = f3.slot_id({"nonce": "22" * 24, "wrapped_key": wrapped})
    check = f3.key_check(OLDER_KEY, OLDER_VAULT, 2, 2)
    wrapping = previous.wrap_key(KEY, VAULT, 2)
    bound = previous.aad(2, OLDER_VAULT, check)
    older = f3.chacha.seal(wrapping, b"\x55" * 24, OLDER_KEY, bound)
    return {"retired id": ident.hex(),
            "retired tag": f3.retired_tag(KEY, VAULT, 2, ident).hex(),
            "older key_check": check.hex(), "previous wrap key": wrapping.hex(),
            "previous wrapped_key": older.hex()}


def check(documents, report):
    """Every computed value is written in the documents."""
    text = "".join(path.read_text(encoding="utf-8") for path in documents)
    for version in (2, 3):
        for name, value in values(version).items():
            if version == 2 and name.startswith("pin "):
                continue
            short = name == "wrapped_key" and version == 2
            wanted = f"{value[:8]}…{value[-8:]}" if short else value
            f3.require(wanted in text, f"format {version} {name} {value} is documented")
            report.done(f"format {version} documented value")
