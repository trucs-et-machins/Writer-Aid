//! An image's metadata record (ADR 0027, kind 7): live with its facts, or a gone marker once
//! it is removed. A record of a state this version does not know is kept as it was read and
//! is never written back changed. The state decides first: a gone marker is gone whatever its
//! other fields look like, and a live record whose fields do not read is unreadable, though its
//! name stays readable through `read_name`.
//! A gone marker whose fields do not read is unreadable, not gone, so its image stays listed.

mod lenient;
#[cfg(test)]
mod limit_tests;
mod picture;
mod show;
#[cfg(test)]
mod tests;

use lenient::gone_of;
pub use lenient::read_name;
pub use picture::{BlobFile, PictureState, picture_state};

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::ids::Id;
use crate::page::Extra;
use crate::time::Timestamp;

/// Longest name of a picture, in characters.
pub const NAME_MAX: usize = 255;
/// Longest side of a stored picture, in pixels.
pub const SIDE_MAX: u32 = 4096;
/// Most bytes a stored picture takes: 8 MiB.
pub const STORED_MAX: u64 = 8 * 1024 * 1024;
/// The formats a stored picture may have.
pub const MIMES: [&str; 2] = ["image/jpeg", "image/png"];

/// Why a record is not read or not accepted. Never carries the writing or the name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AttachmentError {
    /// The bytes are not an object with a `state`.
    #[error("the record is not a picture record")]
    NotARecord,
    /// The object has a known state but its fields do not read.
    #[error("the picture record's fields do not read")]
    Fields,
    /// A stored value is outside the limits.
    #[error("{0}")]
    Limit(&'static str),
}

/// A live picture: the facts of one image stored under `attachments/`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Attachment {
    /// Random id; also the file name. `None` when the stored text has no valid id.
    #[serde(
        default,
        deserialize_with = "lenient_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<Id<()>>,
    /// The name the writer gave the picture; `None` when the record has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// `image/jpeg` or `image/png`.
    #[serde(default)]
    pub mime: String,
    /// Width in pixels.
    #[serde(default)]
    pub width: u32,
    /// Height in pixels.
    #[serde(default)]
    pub height: u32,
    /// Length of the stored bytes.
    #[serde(default)]
    pub bytes: u64,
    /// SHA-256 of the stored bytes, lower-case hex.
    #[serde(default)]
    pub sha256: String,
    /// When it was added.
    #[serde(default = "epoch")]
    pub created: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// Marker left in place of a removed picture's metadata, so the removal reaches every device.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentTombstone {
    /// The picture it replaces; also the file name. `None` when the stored text has no valid id.
    #[serde(
        default,
        deserialize_with = "lenient_id",
        skip_serializing_if = "Option::is_none"
    )]
    pub id: Option<Id<()>>,
    /// When it was written.
    #[serde(default = "epoch")]
    pub deleted: Timestamp,
    /// Keys this version does not know; written back untouched.
    #[serde(flatten)]
    pub extra: Extra,
}

/// A record whose state this version does not know: kept as read, never written over.
#[derive(Clone, PartialEq, Eq)]
pub struct OtherRecord {
    /// The state it has, such as `archived`.
    pub state: String,
    /// The whole object as read, `state` included.
    pub raw: Map<String, Value>,
}

/// What `attachments/<id>.wa` holds: a live picture, a gone marker, or a state not known here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AttachmentRecord {
    /// A picture that is there (its bytes may not be).
    Live(Box<Attachment>),
    /// A removed picture.
    Gone(Box<AttachmentTombstone>),
    /// A state this version does not know.
    Other(Box<OtherRecord>),
}

impl AttachmentRecord {
    /// Reads the record of `plain`. Missing fields take their defaults, as older writers left
    /// them; a state this version does not know reads as `Other`.
    ///
    /// # Errors
    /// [`AttachmentError::NotARecord`] without an object and a `state`;
    /// [`AttachmentError::Fields`] when a known state's fields do not read.
    pub fn read(plain: &[u8]) -> Result<Self, AttachmentError> {
        let Value::Object(mut map) =
            serde_json::from_slice(plain).map_err(|_err| AttachmentError::NotARecord)?
        else {
            return Err(AttachmentError::NotARecord);
        };
        let state = map
            .get("state")
            .and_then(Value::as_str)
            .ok_or(AttachmentError::NotARecord)?
            .to_owned();
        match state.as_str() {
            "live" => {
                map.remove("state");
                let fields = serde_json::from_value(Value::Object(map));
                fields
                    .map(|live| Self::Live(Box::new(live)))
                    .map_err(|_err| AttachmentError::Fields)
            },
            "gone" => {
                map.remove("state");
                Ok(Self::Gone(Box::new(gone_of(map))))
            },
            _ => Ok(Self::Other(Box::new(OtherRecord { state, raw: map }))),
        }
    }

    /// The record as stored: its fields with the `state` key the variant stands for.
    ///
    /// # Errors
    /// [`AttachmentError::Fields`] if a field cannot be written (not expected).
    pub fn write(&self) -> Result<Vec<u8>, AttachmentError> {
        let object = match self {
            Self::Live(live) => tagged("live", live)?,
            Self::Gone(gone) => tagged("gone", gone)?,
            Self::Other(other) => other.raw.clone(),
        };
        serde_json::to_vec(&Value::Object(object)).map_err(|_err| AttachmentError::Fields)
    }

    /// Whether this is a gone marker.
    pub const fn is_gone(&self) -> bool {
        matches!(self, Self::Gone(_))
    }

    /// The name of the picture, when the record has one.
    pub fn name(&self) -> Option<&str> {
        match self {
            Self::Live(live) => live.name.as_deref(),
            Self::Gone(_) => None,
            Self::Other(other) => other.raw.get("name").and_then(Value::as_str),
        }
    }
}

impl Attachment {
    /// Checks the limits a picture must keep to be stored: name, format, size and checksum.
    ///
    /// # Errors
    /// [`AttachmentError::Limit`] naming the first limit that does not hold.
    pub fn check(&self) -> Result<(), AttachmentError> {
        let name = self
            .name
            .as_deref()
            .ok_or(AttachmentError::Limit("the picture has no name"))?;
        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(AttachmentError::Limit("the name is empty or too long"));
        }
        if self.id.is_none() {
            return Err(AttachmentError::Limit("the picture has no id"));
        }
        if !MIMES.contains(&self.mime.as_str()) {
            return Err(AttachmentError::Limit("the picture is not a JPEG or PNG"));
        }
        if self.width == 0 || self.height == 0 || self.width > SIDE_MAX || self.height > SIDE_MAX {
            return Err(AttachmentError::Limit(
                "the picture is not 1 to 4096 pixels",
            ));
        }
        if self.bytes == 0 || self.bytes > STORED_MAX {
            return Err(AttachmentError::Limit("the picture is over 8 MiB"));
        }
        if !is_sha256(&self.sha256) {
            return Err(AttachmentError::Limit("the checksum is not SHA-256"));
        }
        Ok(())
    }
}

/// The object of a live or gone record, with its `state` key.
fn tagged<T: Serialize>(state: &str, value: &T) -> Result<Map<String, Value>, AttachmentError> {
    let Value::Object(mut object) =
        serde_json::to_value(value).map_err(|_err| AttachmentError::Fields)?
    else {
        return Err(AttachmentError::Fields);
    };
    object.insert("state".to_owned(), Value::String(state.to_owned()));
    Ok(object)
}

/// Whether `text` is 64 lower-case hexadecimal characters.
fn is_sha256(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// An id that does not parse reads as no id, so a marker still reads as a marker.
fn lenient_id<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Id<()>>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.and_then(|text| Id::parse(&text).ok()))
}

/// The time an older record without one is taken to have.
pub(super) const fn epoch() -> Timestamp {
    Timestamp::from_millis(0)
}
