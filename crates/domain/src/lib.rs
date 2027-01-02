//! Pure data model for Writer Aid.
//!
//! Plain data plus pure functions: no files, no network, no clock (callers pass
//! "now" in). Other crates encrypt, persist, index and sync these types.
//! Read `AGENTS.md` next to this crate before changing anything.

mod attachment;
mod calendar;
mod close;
mod compare;
mod cut;
mod device;
mod export;
mod fact;
mod ids;
mod import;
mod kind;
mod links;
mod mark;
mod markers;
mod mentions;
mod names;
mod page;
mod pin;
mod rank;
mod relation;
mod replace;
mod sizes;
mod slug;
mod snapshot;
mod starter;
mod stats;
mod story_date;
mod time;
mod words;

pub use attachment::{
    Attachment, AttachmentError, AttachmentRecord, AttachmentTombstone, BlobFile, MIMES, NAME_MAX,
    OtherRecord, PictureState, SIDE_MAX, STORED_MAX, picture_state, read_name,
};
pub use calendar::{
    CONFLICT_TAG, CalendarDate, MAX_DAY, MAX_MONTH_DAYS, MAX_MONTHS, MAX_WEEKDAYS, Month,
    StoryCalendar, calendar_in_use, calendar_pages, from_plain_day, is_calendar, is_version,
    plain_day,
};
pub use close::{Close, Slip, close, find_slips, is_slip};
pub use compare::{
    Change, Comparison, Passage, PassageKind, Run, Side, Span, Style, bring_back, can_come_back,
    compare,
};
pub use cut::notice::{CUT_WORDS, Gone, cut_words, passages_gone};
pub use cut::{CUT_DAYS, Cut, CutDays, CutId, CutTag};
pub use device::lock::{
    FOR_PASSPHRASE, LockAck, LockDue, LockOrder, LockRequest, MAX_EPOCH_JUMP, ack_order, answered,
    lock_due, next_lock_epoch, request_order,
};
pub use device::{BridgeNote, DeviceState, LastOpen, WeekSummary, latest_bridge, week_summary};
pub use export::{
    BackupCounts, BackupMark, BackupOptions, BackupPin, EXPORT_FORMAT, ExportFile, ExportManifest,
    ExportScope, MANIFEST_FILE, MARKS_FILE, ManuscriptFont, ManuscriptStyle, PINS_FILE,
    backup_counts, backup_has_pins, compile_manuscript, export_backup, export_backup_marked,
    export_backup_with, export_markdown, manuscript_docx, manuscript_file_name, rebind_pins,
    select_pins,
};
pub use fact::{FactAt, FieldChange, FieldChanges, add_change, fact_at, in_order};
pub use ids::{
    DeviceId, DeviceTag, ID_TEXT_LEN, Id, IdError, ImageId, MarkId, MarkTag, PageId, PageTag,
    PinId, PinTag, RelationId, RelationTag, SnapshotId, SnapshotTag, VaultId, VaultTag,
};
pub use import::{
    ReadBackup, ReadPage, ReadSnapshot, SkippedFile, read_backup, rebind, rebind_marks,
};
pub use kind::{
    Behavior, FieldDef, FieldType, TemplateSpec, builtin, is_hidden_kind, is_name_kind,
    template_for,
};
pub use links::{Link, LinkTarget, find_links, link_markup};
pub use mark::{Anchor, Mark, MarkKind, MarkRecord, MarkTombstone};
pub use markers::{LooseEnd, LooseEndKind, loose_ends, strip_comments};
pub use mentions::{Mention, find_mentions, link_spans};
pub use names::{Found, Harvested, harvest_names};
pub use page::{Extra, FieldValue, Page, PageMeta, PageRecord, Status, Tombstone};
pub use pin::{LABEL_MAX, MapSpec, PINS_PER_MAP_MAX, POSITION_MAX, Pin, PinRecord, PinTombstone};
pub use rank::{Rank, RankError};
pub use relation::{RELATION_PAIRS, Relation, RelationRecord, RelationTombstone};
pub use replace::{
    Doubt, Edit, EditedText, Finder, Hint, Hit, Match, fit, hint, moved_to, replace_hits, reversed,
    usable,
};
pub use sizes::strip_sizes;
pub use slug::{FieldKey, KEY_MAX_LEN, KeyError, KindKey};
pub use snapshot::{Snapshot, SnapshotRecord, SnapshotTombstone};
pub use starter::starter_templates;
pub use story_date::{DAY_PARTS, StoryDate, StoryMoment, minutes};
pub use time::{DayKey, Timestamp};
pub use words::count_words;
