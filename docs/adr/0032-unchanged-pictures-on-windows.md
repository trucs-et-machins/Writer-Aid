# ADR 0032: Telling an unchanged picture on Windows

- **Status:** accepted (2026-12-27), for backlog item WB-56.
- **Context:** A sync round hashes every image blob, here and in a folder place. On Linux and
  macOS an unchanged one is not read again: length, inode, modification and change time prove
  it. On Windows every blob was read each round, because stable `std` gives neither a file id nor a
  change time (`windows_by_handle` and `windows_change_time` are unstable in Rust 1.100), and
  this workspace forbids `unsafe`, which a direct system call needs.
- **Decision:**
  - `winapi-util` 0.1.11 becomes a direct dependency of `wa-sync`, on Windows only. Its safe
    `file::information` gives length, file index, modification and creation time. The app
    already shipped it (`tauri-utils` → `walkdir` → `same-file`), at this version and with a
    cargo-vet exemption, so `Cargo.lock` gains no crate.
  - The creation time takes the place of the change time. All other rules stay: every field
    must match, and the hash must be taken more than 2 s after both times.
  - A file index of all zeros or all ones means the drive has no usable ids: always read.
  - The file is opened for its attributes only: no byte is read.
- **What is not seen, and for how long:** a rewrite **in place**, of the same length, that also
  sets the old modification time back. Sync tools replace the file, which gives a new id, and
  a plain rewrite moves the modification time. So on Windows no hash is older than a day, in
  the place (as everywhere) and in the working copy; a place is also read in full after each
  unlock. `get`, `put` and `delete` always use the real bytes, so nothing is ever replaced or
  deleted on the word of a kept hash.
- **Alternatives:**
  - Our own system call for the change time: exact, but the first `unsafe` code in the workspace.
  - Length and modification time alone (stable `std`): misses a file replaced by another with
    the same time, which sync tools that copy times can produce.
  - Waiting for `std`: no date. When `change_time` is stable, use it and drop this crate.
