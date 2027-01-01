//! The home key that goes on beneath a key visited: the music leaves a key for one or more of its degrees and comes back,
//! or opens on another degree before its key is settled. The key on whose tonic the music opened is known as the main key when
//! it closes, even after other keys have settled.
//!
//! This reads the chords ranked first as they follow one another and adds nothing to any score. It looks back over a stretch
//! once a later chord shows what the stretch was, and from nothing later than that chord.

mod closes;
mod findings;
mod listener;
mod main_key;
pub mod rules;
mod stretch;

use crate::readers::Finding;
use crate::rules::function::vocabulary::{interpret, interpret_within_degrees};
use crate::rules::key::opening::{has_as_degree, tonic_triad};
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
    /// The key on whose tonic the music opened closes, whatever keys were settled meanwhile.
    MainKey,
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
        degree_of(self.home, self.key)
    }

    /// Names a chord of the stretch as it is heard from home: the tonic of the home key and the tonic of a key visited as
    /// degrees of the home key, and any other chord by way of the degree whose key it is read in, as in "V7/iii". A chord
    /// applied to a degree of the key visited is named by that degree of home, where it is one: V7/iv of vi is V7/ii.
    pub fn from_home(&self, chord: &Label) -> String {
        let read_in = chord.reference_key();
        let figure = Label::new(read_in, None, chord.chord(), chord.bass()).figure();
        match has_as_degree(self.home, read_in) {
            _ if self.is_named_by_home(chord) => {
                Label::new(self.home, None, chord.chord(), chord.bass()).figure()
            }
            true => format!("{figure}/{}", degree_of(self.home, read_in)),
            false => format!("{}/{}", chord.figure(), self.degree()),
        }
    }

    /// Names a chord of the stretch as `from_home` does, as a reading in the home key, by its own numeral there or by way of one degree
    /// of home. A chord that `from_home` names by way of two, `V7/V/iii`, has no such reading.
    pub fn read_from_home(&self, chord: &Label) -> Option<Label> {
        let own = interpret(self.home, chord.chord());
        let by_way_of = |goal: Key| {
            let within = interpret_within_degrees(self.home, chord.chord());
            let applied =
                own.iter().filter_map(|function| function.tonicized).find(|own| own.tonic == goal.tonic);
            applied.or_else(|| {
                within.iter().filter_map(|function| function.tonicized).find(|other| *other == goal)
            })
        };
        let tonicized = match self.is_named_by_home(chord) {
            true => own.iter().any(|function| function.tonicized.is_none()).then_some(None)?,
            false => Some(by_way_of(chord.reference_key())?),
        };
        Some(Label::new(self.home, tonicized, chord.chord(), chord.bass()))
    }

    /// Reports whether the chord has a plain numeral in the home key: one read or applied in that key, its tonic triad, or the
    /// tonic triad of the key visited.
    fn is_named_by_home(&self, chord: &Label) -> bool {
        let is_visited_tonic =
            closes::is_tonic_triad(chord) && chord.key == self.key && has_as_degree(self.home, self.key);
        chord.reference_key() == self.home || chord.chord() == tonic_triad(self.home) || is_visited_tonic
    }
}

pub fn degree_of(home: Key, key: Key) -> String {
    Label::new(home, None, tonic_triad(key), key.tonic).figure()
}

/// Returns the stretches heard within a home key, in time order. A stretch can be heard within two, the one around it and the
/// main key; within each it is told once, from the first chord that shows it.
pub fn visits(chords: &[Label]) -> Vec<Visit> {
    let Some(first) = chords.first() else { return vec![] };
    let mut visits = Listener::opening(chords, first).listen();
    visits.sort_by_key(|visit| visit.first);
    visits
}
