//! Text shared from other apps (Android), without Tauri (ADR 0024, 0030): filed in the Inbox
//! as captures while unlocked; sealed to disk while locked (ADR 0030); held in RAM only when
//! neither works, and filed right after the unlock.

use wa_api::{Capture, Request, SharedReport};
use wa_domain::Timestamp;
use zeroize::Zeroizing;

use crate::paths::Paths;
use crate::sealed;
use crate::session::{Inner, Session, SessionManager};

/// Longest text kept, in characters; the rest is cut.
pub(crate) const MAX_CHARS: usize = 100_000;
/// Most texts held while locked; older ones give way.
pub(crate) const MAX_HELD: usize = 50;

/// Texts waiting for an unlock in RAM, and how many were filed since the UI last asked.
#[derive(Default)]
pub(crate) struct Shared {
    /// Wiped when dropped.
    held: Vec<Zeroizing<String>>,
    /// Captures filed since the last report.
    pub(crate) filed: u32,
    /// Texts dropped since the last report, here or in the plugin, as too many waited.
    dropped: u32,
}

/// `share.take`: adds `texts` (from the share plugin, which already dropped `dropped`),
/// files or seals what it can, and reports.
pub(crate) fn receive(
    manager: &SessionManager,
    texts: Vec<String>,
    open_capture: bool,
    dropped: u32,
) -> SharedReport {
    let now = manager.clock.now();
    let mut inner = manager.lock();
    inner.shared.dropped = inner.shared.dropped.saturating_add(dropped);
    for text in texts {
        if let Some(text) = prepared(text)
            && let Some(text) = place(&mut inner, &manager.paths, text, now)
        {
            hold(&mut inner.shared, text);
        }
    }
    file_held(&mut inner, &manager.paths, now);
    let sealed = sealed::report(&manager.paths, &inner).waiting;
    let shared = &mut inner.shared;
    let report = SharedReport {
        filed: core::mem::take(&mut shared.filed),
        held: u32::try_from(shared.held.len()).unwrap_or(u32::MAX),
        sealed,
        dropped: core::mem::take(&mut shared.dropped),
        open_capture,
    };
    drop(inner);
    if report.filed > 0 || report.held > 0 || report.sealed > 0 {
        log::info!(
            "shared text: {} filed, {} sealed, {} held until unlock",
            report.filed,
            report.sealed,
            report.held
        );
    }
    report
}

/// Files or seals every text held in RAM, if it can. Called after each unlock and each share.
pub(crate) fn file_held(inner: &mut Inner, paths: &Paths, now: Timestamp) {
    let held = core::mem::take(&mut inner.shared.held);
    let mut kept = Vec::new();
    for text in held {
        if let Some(text) = place(inner, paths, text, now) {
            kept.push(text);
        }
    }
    inner.shared.held = kept;
}

/// Files `text` as a capture while unlocked, or seals it while locked or while the open
/// generation lost to another re-key. Hands it back when
/// neither works, so it stays in RAM.
fn place(
    inner: &mut Inner,
    paths: &Paths,
    text: Zeroizing<String>,
    now: Timestamp,
) -> Option<Zeroizing<String>> {
    match sealed::handover::seal_if_lost(inner, paths, &text, now) {
        Ok(true) => return None,
        Ok(false) => {},
        Err(_err) => {
            log::warn!("a shared text could not be sealed; it stays in memory");
            return Some(text);
        },
    }
    match &mut inner.session {
        Session::Unlocked(unlocked) => {
            let before = unlocked.workspace.store().pending();
            let filed = Request::new(&Capture {
                text: text.as_str().to_owned(),
            })
            .and_then(|request| unlocked.workspace.handle(&request, now));
            if unlocked.workspace.store().pending() != before {
                inner.sync.last_write = Some(now);
            }
            match filed {
                Ok(_id) => {
                    inner.shared.filed = inner.shared.filed.saturating_add(1);
                    None
                },
                Err(_err) => {
                    log::warn!("a shared text could not be filed; it stays in memory");
                    Some(text)
                },
            }
        },
        Session::Locked => match sealed::seal_locked(paths, &text, now) {
            Ok(()) => None,
            Err(_err) => {
                log::warn!("a shared text could not be sealed; it stays in memory");
                Some(text)
            },
        },
        Session::NoVault => Some(text),
    }
}

/// Trims and cuts one shared text to [`MAX_CHARS`]; blank text gives nothing.
fn prepared(text: String) -> Option<Zeroizing<String>> {
    let text = Zeroizing::new(text);
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(Zeroizing::new(trimmed.chars().take(MAX_CHARS).collect()))
}

/// Keeps one text in RAM; the oldest gives way when [`MAX_HELD`] wait.
fn hold(shared: &mut Shared, text: Zeroizing<String>) {
    if shared.held.len() >= MAX_HELD {
        shared.held.remove(0);
        shared.dropped = shared.dropped.saturating_add(1);
    }
    shared.held.push(text);
}

#[cfg(test)]
mod tests;
