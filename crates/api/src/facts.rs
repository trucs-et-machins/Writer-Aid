//! What is true on a story day: the facts of a sheet, and its dated relationships, as seen
//! from a dated scene (ADR 0038). Values come as words, ready to show.

use serde::{Deserialize, Serialize};
use wa_domain::{FieldKey, PageId, RelationId};

use crate::Call;
use crate::pages::PageSummary;

/// A change that falls on a day of the scene; the scene may be before or after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeThen {
    /// Its date and time, as the calendar names them.
    pub when: String,
    /// What the fact becomes; `None` when nothing is known from then on.
    pub value: Option<String>,
}

/// One sheet field as it is in a scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FactThen {
    /// The field.
    pub key: FieldKey,
    /// Its name on the sheet, or its key when the sheet no longer has it.
    pub label: String,
    /// What held when the scene's first day began; `None` when nothing is known.
    pub before: Option<String>,
    /// The changes on the scene's days, in story order.
    pub during: Vec<ChangeThen>,
}

/// A dated relationship that holds on a day of the scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelationThen {
    /// The relationship.
    pub id: RelationId,
    /// The page at the other end.
    pub other: PageId,
    /// Its title; empty when that page is not here.
    pub title: String,
    /// What the other page is to this one, such as "partner of".
    pub role: String,
    /// The date it begins, if that is a day of the scene.
    pub began: Option<String>,
    /// The last date it holds, if that is a day of the scene.
    pub ends: Option<String>,
}

/// What is true about one sheet in a scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetThen {
    /// The sheet.
    pub page: PageSummary,
    /// Its facts: in a lens only those that change, else every filled one, in sheet order.
    pub facts: Vec<FactThen>,
    /// Its dated relationships that hold then, by the other page's title.
    pub relations: Vec<RelationThen>,
}

/// A sheet as of a scene.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetAsOf {
    /// The scene it is seen from.
    pub scene: PageSummary,
    /// How the scene's date reads; `None` when it has none, and then `sheet` is `None`.
    pub when: Option<String>,
    /// What is true then.
    pub sheet: Option<SheetThen>,
}

/// Asks for a sheet as of a scene. `NotFound` when either page is not here or in the trash.
/// Sent by the UI on its own, so it does not count as activity.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetSheetAsOf {
    /// The sheet's page.
    pub page: PageId,
    /// The scene, or another dated page of the binder.
    pub scene: PageId,
}

impl Call for GetSheetAsOf {
    const NAME: &'static str = "sheet.as_of";
    type Reply = SheetAsOf;
}
