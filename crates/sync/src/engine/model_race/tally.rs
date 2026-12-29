//! How much of what this test is about its histories held.

/// How often what this test is about happened.
#[derive(Debug, Default, Clone)]
pub(super) struct Tally {
    /// Puts with a fate, and those of `vault.json`.
    pub(super) races: usize,
    pub(super) headers: usize,
    /// The most puts with a fate in one round, those of nested rounds included.
    pub(super) most_in_a_round: usize,
    /// Writes that landed on a version they were not checked against, by kind.
    pub(super) blind: usize,
    pub(super) blind_headers: usize,
    /// Writes that landed after the operation they were sent in.
    pub(super) later: usize,
    /// Puts answered Offline though sent, and those whose read-back was not ours.
    pub(super) cuts: usize,
    pub(super) failed_read_backs: usize,
    pub(super) refused: usize,
}

impl Tally {
    pub(super) fn add(&mut self, more: &Self) {
        self.races += more.races;
        self.headers += more.headers;
        self.most_in_a_round = self.most_in_a_round.max(more.most_in_a_round);
        self.blind += more.blind;
        self.blind_headers += more.blind_headers;
        self.later += more.later;
        self.cuts += more.cuts;
        self.failed_read_backs += more.failed_read_backs;
        self.refused += more.refused;
    }
}
