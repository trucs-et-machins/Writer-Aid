"""Checks of `vault.json`: keyslots, words, retired tags, older keys and stubs."""

import json

import format3 as f3

HEADER_KEYS = {"format", "vault_id", "profile", "created_ms", "key_check", "keyslots"}
OPTIONAL_KEYS = {"retired", "predecessor", "previous_keys"}


def read_json(path):
    """A JSON file."""
    return json.loads(path.read_text(encoding="utf-8"))


def find_header(root, report):
    """Follows the stubs from `v3/vault.json`; returns the header and the stubs."""
    path, stubs = root / "v3" / "vault.json", []
    for _ in range(64):
        data = read_json(path)
        f3.require(data["format"] == 3, "format 3 header or stub")
        if "moved" not in data:
            break
        f3.require(set(data) == {"format", "moved", "vault_id", "key_check"}, "stub keys")
        stubs.append(data)
        later = data["moved"].removeprefix("v3/")
        path = root / "v3" / later / "vault.json"
        f3.require(read_json(path).get("moved") or read_json(path)["vault_id"] == later,
                   "a later header carries its folder's id")
    f3.require("moved" not in data, "stub chain ends")
    f3.require(HEADER_KEYS <= set(data) <= HEADER_KEYS | OPTIONAL_KEYS, "header keys")
    report.done("stubs followed", len(stubs))
    old = root / "v2" / "vault.json"
    if old.exists():
        stub = read_json(old)
        f3.require(stub["format"] == 3 and stub["moved"] == "v3", "format 2 stub")
        stubs.insert(0, stub)
        report.done("format 2 stub")
    return data, stubs


def check_stubs(header, stubs, older, report):
    """Each stub and `predecessor` name a generation whose key the header keeps."""
    entries = {entry["vault_id"]: entry for entry in older}
    for stub in stubs:
        entry = entries.get(stub["vault_id"], {})
        f3.require(entry.get("key_check") == stub["key_check"], "stub names a kept key")
        report.done("stub matches a previous key")
    if "predecessor" in header:
        before = header["predecessor"]
        entry = entries.get(before["vault_id"], {})
        f3.require(entry.get("key_check") == before["key_check"], "predecessor")
        report.done("predecessor matches a previous key")


def open_slots(header, passphrases, words_key, report):
    """Every passphrase opens one slot, the words are the same key."""
    vault_id, profile = f3.id_bytes(header["vault_id"]), f3.PROFILES[header["profile"]]
    aad = f3.keyslot_aad(vault_id, profile)
    used = set()
    for passphrase in passphrases:
        opened = []
        for number, slot in enumerate(header["keyslots"]):
            f3.require(slot["type"] == "passphrase", "slot type")
            kek = f3.passphrase_key(passphrase, slot["kdf"])
            key = f3.unwrap(kek, slot["nonce"], slot["wrapped_key"], aad)
            if key is not None:
                opened.append((number, key))
        f3.require(len(opened) == 1 and opened[0][1] == words_key,
                   "passphrase opens one slot, to the key of the words")
        used.add(opened[0][0])
        report.done("passphrase unlock")
    f3.require(len(used) == len(passphrases), "each passphrase its own slot")
    check = f3.key_check(words_key, vault_id, profile).hex()
    f3.require(check == header["key_check"], "key_check")
    report.done("key_check")
    reject_slot(header, passphrases[0], aad, report)


def reject_slot(header, passphrase, aad, report):
    """A wrong passphrase and a changed wrapped key are refused."""
    for slot in header["keyslots"]:
        kek = f3.passphrase_key(passphrase + "x", slot["kdf"])
        f3.require(f3.unwrap(kek, slot["nonce"], slot["wrapped_key"], aad) is None,
                   "wrong passphrase refused")
        kek = f3.passphrase_key(passphrase, slot["kdf"])
        changed = bytearray.fromhex(slot["wrapped_key"])
        changed[0] ^= 1
        f3.require(f3.unwrap(kek, slot["nonce"], changed.hex(), aad) is None,
                   "changed wrapped key refused")
    report.done("changed or wrong slot refused")


def check_retired(header, key, report):
    """Tombstones carry a tag of this key; no live slot is retired."""
    vault_id, profile = f3.id_bytes(header["vault_id"]), f3.PROFILES[header["profile"]]
    live = {f3.slot_id(slot) for slot in header["keyslots"]}
    for entry in header.get("retired", []):
        ident = bytes.fromhex(entry["id"])
        f3.require(len(ident) == 16 and ident not in live, "retired id is not a live slot")
        tag = f3.retired_tag(key, vault_id, profile, ident).hex()
        f3.require(tag == entry["tag"], "retired tag")
        report.done("retired tag (order of profile and id found by trial)")
