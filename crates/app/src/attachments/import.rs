//! Import of a picked picture (ADR 0027): cleaned first, then written as a blob (write-once),
//! then its metadata record. Each file is one pending write. A failure between the two writes
//! leaves no record, so the picture reads as not here yet.

use wa_api::{ApiError, PictureRefusal};
use wa_domain::{Attachment, Extra, Id, STORED_MAX, Timestamp};
use wa_vault::{ObjectKind, Vault, Zeroizing, write_new_object};

use super::read::sha256_hex;
use super::records::Records;
use super::store::put_live;
use crate::error::AppError;
use crate::images::{CleanImage, OutputFormat, ingest};
use crate::shell::pick_image::read::wire;

/// A cleaned picture, ready to keep: its bytes, its size and its type.
pub(crate) struct Prepared {
    /// The cleaned file; wiped when dropped.
    pub(crate) bytes: Zeroizing<Vec<u8>>,
    /// Width in pixels.
    pub(crate) width: u32,
    /// Height in pixels.
    pub(crate) height: u32,
    /// The type of the cleaned file.
    mime: &'static str,
}

/// Cleans the picked bytes, which stay wiped-on-drop throughout. A refusal is the picture's
/// own fixed word. `report` hears the percent done.
///
/// # Errors
/// [`ApiError::Picture`] when the picture is refused, including one that is still over the
/// stored limit after cleaning.
pub(crate) fn prepare(raw: Zeroizing<Vec<u8>>, report: &dyn Fn(u8)) -> Result<Prepared, ApiError> {
    let CleanImage {
        bytes,
        format,
        width,
        height,
    } = ingest(raw, report).map_err(|refusal| ApiError::Picture(wire(refusal)))?;
    let stored = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
    if stored > STORED_MAX {
        return Err(ApiError::Picture(PictureRefusal::TransparentTooBig));
    }
    let mime = match format {
        OutputFormat::Png => "image/png",
        OutputFormat::Jpeg => "image/jpeg",
    };
    Ok(Prepared {
        bytes,
        width,
        height,
        mime,
    })
}

/// The name a new picture gets until the writer names it: the file name is never kept.
const PLACEHOLDER_NAME: &str = "Picture";

/// Writes the blob of `prepared` as file `id`, then its live record. `written` counts the
/// files written, so a failure after the blob still counts the blob as one pending write.
///
/// # Errors
/// [`AppError`] for a write that fails; a blob written before a failed record stays unreferenced
/// (no sweep, ADR 0027).
pub(crate) fn store(
    vault: &Vault,
    records: &mut Records,
    prepared: &Prepared,
    (id, created): (Id<()>, Timestamp),
    written: &mut u32,
) -> Result<(), AppError> {
    write_new_object(vault, ObjectKind::Blob, &id, &prepared.bytes)?;
    *written += 1;
    let picture = Attachment {
        id: Some(id),
        name: Some(PLACEHOLDER_NAME.to_owned()),
        mime: prepared.mime.to_owned(),
        width: prepared.width,
        height: prepared.height,
        bytes: u64::try_from(prepared.bytes.len()).unwrap_or(u64::MAX),
        sha256: sha256_hex(&prepared.bytes),
        created,
        extra: Extra::new(),
    };
    put_live(vault, records, &picture)?;
    *written += 1;
    Ok(())
}
