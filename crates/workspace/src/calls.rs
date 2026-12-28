//! Call handlers, one module per family of `wa-api` calls.

pub(crate) mod backup;
pub(crate) mod compare;
pub(crate) mod continuity;
pub(crate) mod cuts;
pub(crate) mod dictionary;
pub(crate) mod facts;
pub(crate) mod find;
pub(crate) mod graph;
pub(crate) mod history;
pub(crate) mod inbox;
pub(crate) mod ledger;
pub(crate) mod maps;
pub(crate) mod marks;
pub(crate) mod mentions;
pub(crate) mod names;
pub(crate) mod organize;
pub(crate) mod pages;
pub(crate) mod peek;
pub(crate) mod pins;
pub(crate) mod progress;
pub(crate) mod reading;
pub(crate) mod relations;
pub(crate) mod replace;
pub(crate) mod scenes;
pub(crate) mod story;
pub(crate) mod trash;
