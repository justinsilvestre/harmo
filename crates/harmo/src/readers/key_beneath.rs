//! The home key that goes on beneath a key visited: the music leaves a key for one or more of its degrees and comes back,
//! or opens on another degree before its key is settled.
//!
//! This reads the chords ranked first as they follow one another and adds nothing to any score. It looks back over a stretch
//! once a later chord shows what the stretch was, and from nothing later than that chord.

mod closes;
mod findings;
mod listener;
pub mod rules;

use crate::readers::Finding;
use crate::readers::tonicization::{Notation, Tonicization};
use crate::rules::key::opening::has_as_degree;
use crate::theory::key::Key;
use crate::theory::label::Label;
use listener::Listener;
use serde::Serialize;

/// What showed that a home key goes on beneath the key visited.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ShownBy {
    /// The home key, heard before the visit, comes back after it.
    Return,
    /// The music opens in the key visited, and the home key is the first to be settled.
    Settling,
}

/// A stretch of chords in one key, heard within a home key that goes on beneath it.
#[derive(Clone, PartialEq, Debug)]
pub struct Visit {
    /// The places of its first and last chord.
    pub first: usize,
    pub last: usize,
    pub home: Key,
    pub key: Key,
    pub shown_by: ShownBy,
    /// The chord whose beginning had to be heard before this could be said, or `None` where the end of the music showed it.
    pub known_by: Option<usize>,
    pub found: Vec<Finding>,
}

impl Visit {
    /// Returns the numeral of the visited key's tonic triad in the home key, such as "iii".
    pub fn degree(&self) -> String {
        let Visit { first, last, home, key, .. } = *self;
        Tonicization { first, last, home, key, notation: Notation::BriefKeyArea }.degree()
    }

    /// Names a chord of the stretch as it is heard from home: the tonic of the key visited as a degree of the home key,
    /// and any other chord by its numeral in the key visited, as in "V7/iii".
    pub fn from_home(&self, chord: &Label) -> String {
        let is_visited_tonic = chord.tonicized.is_none()
            && chord.root == self.key.tonic
            && has_as_degree(self.home, self.key)
            && closes::is_tonic_triad(chord);
        match is_visited_tonic {
            true => Label::new(self.home, None, chord.chord(), chord.bass()).figure(),
            false => format!("{}/{}", chord.figure(), self.degree()),
        }
    }
}

/// Returns the stretches heard within a home key, in time order, each once. Where two chords show it in turn, the first is
/// kept, since a listener has said it by then.
pub fn visits(chords: &[Label]) -> Vec<Visit> {
    let Some(first) = chords.first() else { return vec![] };
    let mut visits = Listener::opening(chords, first).listen();
    visits.sort_by_key(|visit| visit.first);
    visits
}
