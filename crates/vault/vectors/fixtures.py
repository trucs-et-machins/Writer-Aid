"""The golden format 3 fixtures, read only."""

import format3 as f3
import headers
import objects
import previous

NAMES = ("format-3-a", "format-3-b", "format-2-moved")


def check(golden, name, word_list, report):
    """Everything that can be checked about one fixture."""
    root = golden / name
    expected = headers.read_json(root / "expected.json")
    header, stubs = headers.find_header(root, report)
    key = f3.words_to_key(expected["test_only_recovery_words"], word_list)
    report.done("24 words")
    headers.open_slots(header, expected["test_only_passphrases"], key, report)
    headers.check_retired(header, key, report)
    older = previous.unwrap_all(header, key, report)
    headers.check_stubs(header, stubs, older, report)
    objects.check_older(root, older, report)
    vault_id, profile = f3.id_bytes(header["vault_id"]), f3.PROFILES[header["profile"]]
    folder = root / "v3" / header["vault_id"]
    payloads = objects.open_folder(folder, key, vault_id, profile, 3, report)
    objects.compare_records(payloads, expected["records"], report)
    objects.refuse_changes(folder, key, vault_id, profile, 3, report)
    objects.check_secret(root / "secret.sealed", key, vault_id, profile,
                         expected["secret"], report)
