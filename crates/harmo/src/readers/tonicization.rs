//! The tonicizations of a reading: the stretches that turn toward another key for a moment
//! and are heard within the key around them.
//!
//! This reads a finished reading and adds nothing to any score.
//! It decides by the conditions of the bench's tonicization equivalence, with the same code.

pub mod key_areas;
pub mod rules;
pub mod tonicized_keys;
pub mod trace;

use crate::score::frames::LabelRuns;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use key_areas::key_areas;
use tonicized_keys::{brief_area_homes, tonicized_keys};

/// How a reading writes a tonicization.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Notation {
    /// The reading stays in its key and writes the chords relative to the tonicized key, as in V7/V.
    AppliedChords,
    /// The reading changes key, comes back at once to the key it left,
    /// and does not confirm the key between.
    BriefKeyArea,
}

/// A stretch of a reading that tonicizes one key within another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tonicization {
    /// The indices of the first and the last chord of the stretch.
    pub first: usize,
    pub last: usize,
    /// The key around the stretch, which the listener keeps as the key.
    pub home: Key,
    /// The key that the stretch turns toward.
    pub key: Key,
    pub notation: Notation,
}

impl Tonicization {
    /// Returns the Roman numeral of the tonicized key's tonic triad in the key around it, such as "V".
    pub fn degree(&self) -> String {
        let quality = match self.key.mode {
            Mode::Major => Quality::Major,
            Mode::Minor => Quality::Minor,
        };
        Label::new(self.home, None, Chord::new(self.key.tonic, quality), self.key.tonic).figure()
    }
}

/// Lists the tonicizations of a reading, given as its chords in order.
/// Neighboring chords that turn toward the same key within the same key form one tonicization.
/// A chord applied to another key inside a brief key area is not listed apart from that area.
pub fn tonicizations(chords: &[Label]) -> Vec<Tonicization> {
    let labels: Vec<Option<Label>> = chords.iter().copied().map(Some).collect();
    let mut found: Vec<Tonicization> = Vec::new();
    for (index, turn) in turns(&labels).into_iter().enumerate() {
        let Some((home, key, notation)) = turn else {
            continue;
        };
        let continues =
            |last: &&mut Tonicization| last.last + 1 == index && (last.home, last.key) == (home, key);
        match found.last_mut().filter(continues) {
            Some(last) => {
                last.last = index;
                last.notation = if notation == Notation::BriefKeyArea { notation } else { last.notation };
            }
            None => found.push(Tonicization { first: index, last: index, home, key, notation }),
        }
    }
    found
}

/// Returns, for each label that turns toward another key, the key around it, that key and the notation.
/// The labels may be chords in order or frames.
pub fn turns(labels: &[Option<Label>]) -> Vec<Option<(Key, Key, Notation)>> {
    let runs = LabelRuns::new(labels);
    let applied = tonicized_keys(labels, &runs);
    let homes = nested_area_homes(labels);
    let turn = |index: usize| {
        let label = labels[index]?;
        let in_area = homes[index].map(|home| (home, label.key, Notation::BriefKeyArea));
        let applied = applied[runs.of[index] as usize].map(|key| (label.key, key, Notation::AppliedChords));
        in_area.or(applied)
    };
    (0..labels.len()).map(turn).collect()
}

/// Returns, for each chord of a brief, unconfirmed key area, the key around the area.
/// The key around an area is one the listener keeps, so an area that follows a nested one is not nested itself:
/// in C–G–C–G–C the G areas lie within C, and the C area between them is not within G.
/// An area on the tonic of the key around it is a change of mode, which keeps the tonic
/// (Kostka, Payne and Almén 2023, p. 300), so it tonicizes nothing.
fn nested_area_homes(labels: &[Option<Label>]) -> Vec<Option<Key>> {
    let brief = brief_area_homes(labels);
    let mut homes = vec![None; labels.len()];
    let mut follows_nested = false;
    for area in key_areas(labels) {
        let home = brief[area.start].filter(|home| !follows_nested && home.tonic != area.key.tonic);
        homes[area.start..area.end].fill(home);
        follows_nested = home.is_some();
    }
    homes
}

#[cfg(test)]
mod tests;
