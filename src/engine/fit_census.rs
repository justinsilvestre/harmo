//! A census of what the beam holds under the trial basis of keeping hypotheses by fit (see `fit`).

use super::layers::Layers;
use super::model::{Category, KeyHypothesisId};
use super::pending::{Pending, PendingKeyHypothesis};
use crate::pitch::pitch_class;
use crate::theory::key::{Key, Mode};
use serde::Serialize;
use std::collections::HashSet;

/// What the beam held after each slice, summed over slices: how many hypotheses, distinct keys, chords and
/// readings, and the hypotheses by the category of their latest reading's function and by how its key relates
/// to the best hypothesis's. Each count is also given for the hypotheses beyond `BEAM_MARGIN` of the best, which
/// the pruning by score would have dropped.
#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq)]
pub struct Census {
    pub slices: u64,
    pub held: u64,
    pub keys: u64,
    pub chords: u64,
    pub readings: u64,
    /// Diatonic, mixture, chromatic, applied.
    pub by_category: [u64; 4],
    /// The best hypothesis's key; a closely related key, whose signature differs by one accidental at most;
    /// the parallel key; another key.
    pub by_relation: [u64; 4],
    /// Hypotheses whose latest reading is not diatonic and whose segment before it is in another key, or none:
    /// a chord heard as applied, borrowed or chromatic in a key that the interpretation had not yet heard.
    pub unprepared: u64,
    pub beyond: u64,
    pub beyond_unprepared: u64,
    pub beyond_by_category: [u64; 4],
    pub beyond_by_relation: [u64; 4],
}

/// The beam margin of the pruning by score, against which the census counts the hypotheses held beyond it.
const BEAM_MARGIN: f32 = 3.5;

impl Census {
    /// Adds the beam after one slice, best first.
    pub fn add(&mut self, pending: &Pending, beam: &[PendingKeyHypothesis], layers: &Layers) {
        let Some(best) = beam.first() else { return };
        let (best_score, best_key) = (pending.score(best), pending.segment(best).function.key);
        self.slices += 1;
        let mut keys = HashSet::new();
        let mut chords = HashSet::new();
        let mut readings = HashSet::new();
        for hypothesis in beam {
            let segment = pending.segment(hypothesis);
            let chord = (segment.heard.chord, segment.heard.bass_tpc());
            keys.insert(segment.function.key);
            chords.insert(chord);
            readings.insert((chord, segment.function));
            let category = segment.function.category as usize;
            let relation = relation(best_key, segment.function.key);
            let before = hypothesis.previous;
            let is_unprepared = segment.function.category != Category::Diatonic
                && (before == KeyHypothesisId::NONE
                    || layers.key.get(before).unit.key != segment.function.key);
            self.unprepared += is_unprepared as u64;
            self.held += 1;
            self.by_category[category] += 1;
            self.by_relation[relation] += 1;
            if best_score - pending.score(hypothesis) > BEAM_MARGIN {
                self.beyond += 1;
                self.beyond_unprepared += is_unprepared as u64;
                self.beyond_by_category[category] += 1;
                self.beyond_by_relation[relation] += 1;
            }
        }
        self.keys += keys.len() as u64;
        self.chords += chords.len() as u64;
        self.readings += readings.len() as u64;
    }

    pub fn sum(&mut self, other: &Census) {
        let add = |a: &mut [u64; 4], b: &[u64; 4]| a.iter_mut().zip(b).for_each(|(x, y)| *x += y);
        self.slices += other.slices;
        self.held += other.held;
        self.keys += other.keys;
        self.chords += other.chords;
        self.readings += other.readings;
        self.beyond += other.beyond;
        self.unprepared += other.unprepared;
        self.beyond_unprepared += other.beyond_unprepared;
        add(&mut self.by_category, &other.by_category);
        add(&mut self.by_relation, &other.by_relation);
        add(&mut self.beyond_by_category, &other.beyond_by_category);
        add(&mut self.beyond_by_relation, &other.beyond_by_relation);
    }
}

/// Returns how key `other` relates to key `key`: 0 the same, 1 closely related, 2 parallel, 3 other.
fn relation(key: Key, other: Key) -> usize {
    let (tonic, other_tonic) = (pitch_class(key.tonic) as usize, pitch_class(other.tonic) as usize);
    if tonic == other_tonic {
        return if key.mode == other.mode { 0 } else { 2 };
    }
    let fifths = |tonic: usize, mode: Mode| match mode {
        Mode::Major => tonic * 7 % 12,
        Mode::Minor => (tonic + 3) * 7 % 12,
    };
    let distance = (fifths(tonic, key.mode) + 12 - fifths(other_tonic, other.mode)) % 12;
    if distance <= 1 || distance == 11 { 1 } else { 3 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pitch::tpc_from_name;

    fn key(tonic: &str, mode: Mode) -> Key {
        Key::new(tpc_from_name(tonic).unwrap(), mode)
    }

    #[test]
    fn the_relative_minor_is_closely_related() {
        assert_eq!(relation(key("C", Mode::Major), key("A", Mode::Minor)), 1);
    }

    #[test]
    fn the_dominant_of_the_relative_minor_is_closely_related() {
        assert_eq!(relation(key("C", Mode::Major), key("E", Mode::Minor)), 1);
    }

    #[test]
    fn a_whole_step_up_is_another_key() {
        assert_eq!(relation(key("C", Mode::Major), key("D", Mode::Major)), 3);
    }

    #[test]
    fn the_same_tonic_in_the_other_mode_is_parallel() {
        assert_eq!(relation(key("C", Mode::Major), key("C", Mode::Minor)), 2);
    }
}
