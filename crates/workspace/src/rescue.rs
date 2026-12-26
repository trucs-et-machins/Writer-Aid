//! Writing an object again from memory, when its file was damaged while the vault was open.

use wa_domain::Id;

use crate::state::State;
use crate::store::{Store, StoreError};

/// Saves what `state` holds as `<folder>/<id>.wa` once more. False if it holds nothing by
/// that name.
pub(crate) fn write_again<S: Store>(
    state: &State,
    store: &mut S,
    folder: &str,
    id: [u8; 16],
) -> Result<bool, StoreError> {
    match folder {
        "pages" => {
            let id = Id::from_bytes(id);
            if let Some(page) = state.pages.get(&id) {
                return store.put_page(page).map(|()| true);
            }
            saved(state.tombstones.get(&id), |it| store.put_tombstone(it))
        },
        "snapshots" => saved(state.snapshots.get(&Id::from_bytes(id)), |it| {
            store.put_snapshot(it)
        }),
        "devices" => saved(
            state
                .devices
                .get(&Id::from_bytes(id))
                .filter(|it| it.device == state.me),
            |it| store.put_device(it),
        ),
        "marks" => saved(state.marks.get(&Id::from_bytes(id)), |it| {
            store.put_mark(it)
        }),
        "relations" => saved(state.relations.get(&Id::from_bytes(id)), |it| {
            store.put_relation(it)
        }),
        "pins" => saved(state.pins.get(Id::from_bytes(id)), |it| store.put_pin(it)),
        _ => Ok(false),
    }
}

/// Saves `held` with `put`; false without one.
fn saved<T>(
    held: Option<&T>,
    put: impl FnOnce(&T) -> Result<(), StoreError>,
) -> Result<bool, StoreError> {
    held.map_or(Ok(false), |it| put(it).map(|()| true))
}
