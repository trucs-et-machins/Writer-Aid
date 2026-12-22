//! Writer Aid desktop and Android shell (Tauri 2).
//!
//! The UI talks to one command, `call`. Vault, sync, settings and folder export are answered
//! here by the session manager; every other call goes to `wa-workspace`.
//! Read `AGENTS.md` next to this crate before changing anything.

// Until the import (F4b) calls it, the image metadata is compiled for the tests only: an unused
// item fails the clippy gate, and the unlock hold needs its first reader.
#[cfg(test)]
mod attachments;
mod biometric;
mod clock;
mod error;
mod export;
mod fence;
mod files;
mod hardening;
mod import;
mod load;
mod paths;
mod rekey;
mod session;
mod settings;
mod shared;
mod shell;
mod store;
mod sync;
mod timers;
mod typed_path;

#[cfg(test)]
mod tests;

/// Starts the app and blocks until it exits.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    shell::run();
}
