//! Reads a `PROPFIND` reply: strict where a mistake could hide a file.
//!
//! The reply counts only if it is complete to the closing tag. A `DOCTYPE`, an unknown entity
//! or too deep a nesting refuses it, so nothing in it can grow or point elsewhere.

use quick_xml::escape::resolve_xml_entity;
use quick_xml::events::{BytesRef, Event};
use quick_xml::name::{Namespace, ResolveResult};
use quick_xml::reader::NsReader;

use crate::error::SyncError;

/// The body of every `PROPFIND`: the few properties used.
pub(super) const ASK: &[u8] = br#"<?xml version="1.0" encoding="utf-8"?><d:propfind xmlns:d="DAV:"><d:prop><d:resourcetype/><d:getetag/><d:getcontentlength/></d:prop></d:propfind>"#;
const DAV: Namespace<'_> = Namespace("DAV:");
/// Deepest nesting read.
const MAX_DEPTH: usize = 32;

/// One entry of a listing, as the server says it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(super) struct Found {
    /// Its address: a path or a whole URL, percent-encoded.
    pub(super) href: String,
    /// The `ETag`, if the server gave one.
    pub(super) tag: Option<String>,
    /// The size in bytes, if given.
    pub(super) size: Option<u64>,
    /// Whether it is a folder.
    pub(super) folder: bool,
    /// Whether the server refuses it: a status other than 2xx for the entry itself.
    pub(super) refused: bool,
}

/// The elements that matter; everything else is `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Name {
    Multistatus,
    Response,
    Href,
    Propstat,
    Prop,
    Status,
    Tag,
    Length,
    Type,
    Collection,
    Other,
}

impl Name {
    fn of(namespace: &ResolveResult<'_>, local: &str) -> Self {
        if *namespace != ResolveResult::Bound(DAV) {
            return Self::Other;
        }
        match local {
            "multistatus" => Self::Multistatus,
            "response" => Self::Response,
            "href" => Self::Href,
            "propstat" => Self::Propstat,
            "prop" => Self::Prop,
            "status" => Self::Status,
            "getetag" => Self::Tag,
            "getcontentlength" => Self::Length,
            "resourcetype" => Self::Type,
            "collection" => Self::Collection,
            _ => Self::Other,
        }
    }
}

/// What was read so far.
#[derive(Default)]
struct Reading {
    path: Vec<Name>,
    text: String,
    entry: Found,
    /// Properties of the open `propstat`, taken over once its status is known to be 2xx.
    props: Found,
    props_ok: bool,
    entries: Vec<Found>,
    done: bool,
}

/// The entries of a listing.
///
/// # Errors
/// `Protocol` for anything but one complete `multistatus`.
pub(super) fn entries(body: &[u8]) -> Result<Vec<Found>, SyncError> {
    let text = core::str::from_utf8(body).map_err(|_err| broken())?;
    let mut reader = NsReader::from_str(text.trim_start_matches('\u{feff}'));
    let mut reading = Reading::default();
    loop {
        let (namespace, event) = reader.read_resolved_event().map_err(|_err| broken())?;
        match event {
            Event::Start(tag) => {
                reading.open(Name::of(&namespace, tag.local_name().into_inner()))?;
            },
            Event::Empty(tag) => {
                reading.open(Name::of(&namespace, tag.local_name().into_inner()))?;
                reading.close()?;
            },
            Event::End(_) => reading.close()?,
            Event::Text(part) => reading.text.push_str(&part),
            Event::CData(part) => reading.text.push_str(&part),
            Event::GeneralRef(part) => reading.text.push_str(&entity(&part)?),
            Event::Decl(_) | Event::PI(_) | Event::Comment(_) => {},
            Event::Eof if reading.done => return Ok(reading.entries),
            Event::DocType(_) | Event::Eof => return Err(broken()),
        }
    }
}

impl Reading {
    fn open(&mut self, name: Name) -> Result<(), SyncError> {
        let root = self.path.is_empty();
        let misplaced = self.done || (root != (name == Name::Multistatus));
        if misplaced || self.path.len() >= MAX_DEPTH {
            return Err(broken());
        }
        self.text.clear();
        self.path.push(name);
        match *self.path {
            [Name::Multistatus, Name::Response] => self.entry = Found::default(),
            [Name::Multistatus, Name::Response, Name::Propstat] => {
                self.props = Found::default();
                self.props_ok = true;
            },
            _ => {},
        }
        Ok(())
    }

    fn close(&mut self) -> Result<(), SyncError> {
        use Name::{
            Collection, Href, Length, Multistatus, Prop, Propstat, Response, Status, Tag, Type,
        };
        let text = core::mem::take(&mut self.text);
        let text = text.trim();
        match *self.path {
            [Multistatus] => self.done = true,
            [Multistatus, Response] => self.entries.push(core::mem::take(&mut self.entry)),
            [Multistatus, Response, Href] => text.clone_into(&mut self.entry.href),
            [Multistatus, Response, Status] => self.entry.refused = !is_ok(text)?,
            [Multistatus, Response, Propstat] if self.props_ok => {
                self.entry.folder |= self.props.folder;
                self.entry.tag = self.props.tag.take().or_else(|| self.entry.tag.take());
                self.entry.size = self.props.size.or(self.entry.size);
            },
            [Multistatus, Response, Propstat, Status] => self.props_ok = is_ok(text)?,
            [Multistatus, Response, Propstat, Prop, Tag] => self.props.tag = tag(text),
            [Multistatus, Response, Propstat, Prop, Length] => {
                self.props.size = text.parse().ok();
            },
            [Multistatus, Response, Propstat, Prop, Type, Collection] => self.props.folder = true,
            _ => {},
        }
        self.path.pop().map(|_name| ()).ok_or_else(broken)
    }
}

/// An `ETag` in one form: without the quotes, and without the `W/` that Apache puts before the
/// tag of a file written less than a second ago, in downloads but not in listings.
pub(super) fn tag(text: &str) -> Option<String> {
    let text = text.trim();
    let text = text.strip_prefix("W/").unwrap_or(text);
    let text = text
        .strip_prefix('"')
        .and_then(|rest| rest.strip_suffix('"'))
        .unwrap_or(text);
    let plain = text
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && byte != b'"');
    (plain && !text.is_empty()).then(|| text.to_owned())
}

/// Whether a status line such as `HTTP/1.1 200 OK` says 2xx.
fn is_ok(line: &str) -> Result<bool, SyncError> {
    let code = line.split_ascii_whitespace().nth(1);
    let code: u16 = code.and_then(|it| it.parse().ok()).ok_or_else(broken)?;
    Ok((200..300).contains(&code))
}

/// The text of `&#…;` or of one of the five entities XML itself defines.
fn entity(part: &BytesRef<'_>) -> Result<String, SyncError> {
    if let Some(ch) = part.resolve_char_ref().map_err(|_err| broken())? {
        return Ok(ch.to_string());
    }
    resolve_xml_entity(part)
        .map(str::to_owned)
        .ok_or_else(broken)
}

fn broken() -> SyncError {
    SyncError::Protocol("the listing is not complete XML".to_owned())
}

#[cfg(test)]
mod tests;
