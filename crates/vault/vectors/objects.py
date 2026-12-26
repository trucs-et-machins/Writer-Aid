"""Checks of the envelope files of one key generation."""

import json

import format3 as f3


def open_folder(folder, key, vault_id, profile, version, report):
    """Opens every `.wa` file; returns `{relative path: payload}`."""
    objects = f3.objects_key(key, vault_id, profile, version)
    payloads = {}
    for path in sorted(folder.glob("*/*.wa")):
        kind = f3.KINDS[path.parent.name]
        payload = f3.open_envelope(objects, kind, vault_id, f3.id_bytes(path.stem),
                                   path.read_bytes(), version)
        payloads[f"{path.parent.name}/{path.name}"] = payload
        report.done(f"format {version} {path.parent.name} envelope")
    return payloads


def compare_records(payloads, records, report):
    """Every record is the one the fixture's `expected.json` names, under its name."""
    f3.require(set(payloads) == set(records), "the files are the expected records")
    for name, payload in payloads.items():
        record = json.loads(payload)
        f3.require(record == records[name], f"record {name} differs")
        stem = name.split("/")[1].removesuffix(".wa")
        for holder in (record, record.get("meta") or {}):
            for field in ("id", "device"):
                if field in holder and holder is record:
                    f3.require(holder[field] == stem, f"{name}: {field} is not the name")
                    report.done("name equals the id inside")
                elif field == "id" and field in holder:
                    f3.require(holder[field] == stem, f"{name}: meta id is not the name")
                    report.done("name equals the id inside")
        report.done("record equals expected.json")


def check_older(root, older, report):
    """Opens the folders of the older generations this fixture still holds."""
    for entry in older:
        version, ident = entry["format"], entry["vault_id"]
        folder = root / "v2" if version == 2 else root / "v3" / ident
        if not any(folder.glob("*/*.wa")):
            continue
        vault_id, key = f3.id_bytes(ident), entry["key"]
        payloads = open_folder(folder, key, vault_id, entry["profile"], version, report)
        for name, payload in payloads.items():
            record = json.loads(payload)
            stem = name.split("/")[1].removesuffix(".wa")
            for field in ("id", "device"):
                if field in record:
                    f3.require(record[field] == stem, f"{name}: {field} is not the name")
        refuse_changes(folder, key, vault_id, entry["profile"], version, report)


def refuse_changes(folder, key, vault_id, profile, version, report):
    """A changed byte in any part, or a wrong name or kind, is refused."""
    objects = f3.objects_key(key, vault_id, profile, version)
    for kind_dir in sorted(p for p in folder.iterdir() if p.is_dir()):
        path = sorted(kind_dir.glob("*.wa"))[0]
        kind, object_id = f3.KINDS[kind_dir.name], f3.id_bytes(path.stem)
        data = path.read_bytes()
        for offset in (0, 4, 5, 21, 37, 61, len(data) // 2, len(data) - 1):
            changed = bytearray(data)
            changed[offset] ^= 1
            _refused(objects, kind, vault_id, object_id, bytes(changed), version)
        _refused(objects, kind % 9 + 1, vault_id, object_id, data, version)
        _refused(objects, kind, vault_id, bytes(16), data, version)
        _refused(objects, kind, vault_id, object_id, data[:-1], version)
        report.done(f"changed bytes refused, {kind_dir.name}")


def _refused(objects, kind, vault_id, object_id, data, version):
    """Fails the check if the envelope opens."""
    try:
        f3.open_envelope(objects, kind, vault_id, object_id, data, version)
    except f3.Damaged:
        return
    raise SystemExit("CHECK FAILED: a changed envelope opened")


def check_secret(path, key, vault_id, profile, expected, report):
    """The sealed secret: kind 4, object id zero."""
    objects = f3.objects_key(key, vault_id, profile)
    payload = f3.open_envelope(objects, 4, vault_id, bytes(16), path.read_bytes())
    f3.require(payload == expected.encode(), "sealed secret")
    report.done("sealed secret")
    changed = bytearray(path.read_bytes())
    changed[-1] ^= 1
    _refused(objects, 4, vault_id, bytes(16), bytes(changed), 3)
    report.done("changed bytes refused, secret")
