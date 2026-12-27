# ADR 0030: The sealed inbox

- **Status:** accepted (2026-12-26), for backlog item WB-02. Amends [ADR 0024](0024-shared-text-in-memory.md).
- **Context:** An idea or a shared quote often comes while the vault is locked. Without its
  keys nothing could be stored, so shared text waited in memory and was lost if the app
  closed. With a public key, a locked app can write what only the unlocked vault reads.
- **Decision:**
  - **Key.** The X25519 secret is an HKDF subkey of the vault key (label `inbox` of the
    vault's format, vault id, profile), never stored. Passphrase changes and recovery keep it;
    a re-key makes a new one. Its public half is written to `local/inbox-key` of the slot in
    use at every unlock. Until the first unlock after the update, nothing can be sealed.
  - **Capture.** `local/inbox/<capture id>.was`, one file per capture, written once with
    `fsx::write_new`. The payload is JSON: `text`, `at` (when it was sealed), `extra`.
  - **Bytes.** `WAS1` ‖ profile ‖ vault id 16 ‖ capture id 16 ‖ ephemeral public key 32 ‖
    ciphertext ‖ tag 16. The first 69 bytes are the AAD. Key (32) and nonce (24) each come from
    HKDF-SHA256(ikm = X25519 shared secret, no salt, info = `writer-aid/inbox/1/seal` ‖ `/key`
    or `/nonce` ‖ header ‖ recipient public key); XChaCha20-Poly1305; the envelope's length
    prefix and Padmé padding. A shared secret of zero is refused. At most 4 MiB of payload.
  - **Local only.** Nothing here syncs. After the unlock a capture is an ordinary page, so the
    vault format is unchanged and older apps are not affected.
  - **Unlock.** Every way to open the vault files the waiting captures: for each file, open it,
    write the page **under the capture's own id**, then delete the file. A crash in between
    finds the id taken and only deletes the file: never lost, never twice. A page that exists
    or was purged is never overwritten. A capture under the id of a synced page whose file is
    missing here is forged: it stays on disk.
  - **Re-key.** Captures left in an older slot are opened with that generation's key
    (`open_previous`) and filed in the vault in use. The new slot gets its key file at the switch.
  - **A re-key that lost** ([ADR 0026](0026-second-rekey.md)): the winner does not hold its key.
    Nothing is filed in the losing generation; at its last unlock each capture is sealed again,
    same id, for the older generation both came from, and filed once the winner is followed.
    Until then the winner's passphrase is refused with the reason. A damaged file moves as it is.
    A capture taken while the losing vault is open is sealed for that older generation too.
  - **Removing the old folder** first moves what still waits in an older slot to the slot in
    use the same way, and removes nothing if that fails.
  - **Failure.** A file that does not open is kept, counted, and tried again at each unlock.
    At most 500 captures wait: the next is refused with a clear message, never by dropping an
    older one. Kept files are not among those 500 (WB-75).
  - **Kept files are marked** (WB-75) in `local/inbox-unreadable.json` of their slot (ids only,
    rewritten by each unlock), so the counts hold after a restart: `damaged` (the slot's key does
    not open it) or `other` (not filed for a reason that may pass, or no key kept for its slot).
  - **Only the writer lets a damaged file go** (WB-75): Inbox › Remove… asks first, then
    `inbox.discard_damaged`, with the vault open, tries each file once more and deletes those that
    were marked damaged and still are. `other` ones are never offered.
  - **Shared text** is sealed while locked. Only if that fails does it wait in memory (ADR 0024).
  - **Forget** counts waiting captures as unsynced work and removes them with the slot.
  - **Dependency:** `x25519-dalek` 3 (with `curve25519-dalek` 5), the RustCrypto-compatible
    X25519; maintained, `no_std`, constant time.
- **Consequences:**
  - A thief of the locked device can add captures, not read them. The locked app never shows
    what it sealed, only how many wait.
  - The device learns nothing about who wrote a capture: it can be forged by whoever can
    write to the app's folder. It arrives as plain text in the Inbox and is treated as such.
  - Whoever can write there can also replace the public key file, and then read captures made
    until the next unlock, which writes the right key back and keeps those it cannot open.
    A locked app has no secret to check the file with.
  - File count, padded sizes and times are visible on the device.
  - A device lost before its next unlock takes its waiting captures with it.
- **Alternatives:** the public key in `vault.json` (its reader refuses unknown keys: a new
  vault format); syncing sealed files (a new synced kind, and every device filing the same
  capture); the `hpke` crate (more code than one fixed suite needs); a random key pair sealed
  in the vault (one more secret to carry through a re-key).
