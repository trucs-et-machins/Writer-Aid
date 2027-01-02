//! Echoes: phrases of several words that come back in the manuscript, strongest first
//! (ADR 0044). Pure and in memory; positions are byte offsets in the bodies given.

use core::ops::Range;

/// Where a phrase stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EchoAt {
    /// Index of the body, in the list given.
    pub body: usize,
    /// Its bytes there.
    pub at: Range<usize>,
}

/// A phrase that comes back.
#[derive(Clone, PartialEq, Eq)]
pub struct FoundEcho {
    /// The phrase as compared: the same for every place.
    pub key: String,
    /// The phrase as written most often (the first one, if several are).
    pub phrase: String,
    /// Words between the two places nearest to each other.
    pub nearest: usize,
    /// Every place, in order, never overlapping.
    pub places: Vec<EchoAt>,
}

/// The phrases that come back in `bodies` (in reading order), strongest first, none of them
/// made of `names` (titles and aliases of the wiki).
pub fn find_echoes(bodies: &[&str], names: &[String]) -> Vec<FoundEcho> {
    let _ = (bodies, names);
    Vec::new()
}

/// The phrase at `at` in `body` as [`FoundEcho::key`] has it; `None` when the range does not
/// hold whole words of one.
pub fn echo_key(body: &str, at: Range<usize>) -> Option<String> {
    let _ = (body, at);
    None
}

/// Shows counts only: the phrase is the writer's text.
impl core::fmt::Debug for FoundEcho {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("FoundEcho")
            .field("nearest", &self.nearest)
            .field("places", &self.places.len())
            .finish_non_exhaustive()
    }
}
