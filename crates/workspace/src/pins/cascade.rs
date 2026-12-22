//! The purge cascade for pins: a pin of a purged page or map becomes its marker (ADR 0029).

use wa_api::ApiError;
use wa_domain::PageId;

use crate::ctx::Ctx;

/// Replaces every pin on a page or map `purged` says yes to by its marker; answers how many.
/// A copy flagged `conflict` holds an edit made meanwhile, so it is never marked (ADR 0018).
/// A failed write skips only that pin; the first error is answered once all were tried.
pub(crate) fn purge_pins(
    cx: &mut Ctx<'_>,
    purged: impl Fn(PageId) -> bool,
) -> Result<usize, ApiError> {
    let doomed: Vec<_> = cx
        .state
        .pins
        .all()
        .filter(|pin| !pin.conflict && (purged(pin.map) || purged(pin.page)))
        .map(|pin| pin.id)
        .collect();
    let (mut written, mut failed) = (0, None);
    for id in doomed {
        match cx.remove_pin(id) {
            Ok(()) => written += 1,
            Err(err) => failed = failed.or(Some(err)),
        }
    }
    failed.map_or(Ok(written), Err)
}
