//! The readings offered by the listener states taken as the readings a listener holds: the options of an unsettled
//! reading (`unsettled`), and the answers to the open questions of one reading, are one reading
//! (docs/design/listener-state.md, principles 2 and 3, decisions 1, 5 and 18).
//!
//! The open questions whose answers are offered as labels of their own are:
//! - the answers that the offering adds after a reading (`answers`): the chord named in the key held and in the
//!   local tonic, the dominant whose root is silent named either way, a chord borrowed from the parallel minor named
//!   in it, and a common chord named in the key a later sign brings in. Each is an answer of the reading it follows;
//! - which key names a chord, and which local tonic, if any, is in play (decisions 5 and 18): readings of one chord
//!   over one bass whose holders hold the same key, each named in that key or in a local tonic its holder holds in
//!   play beside it. The mode of a key is a less settled part of the reading than its tonic ("change of mode, or
//!   mode mixture", Kostka, Payne and Almén 2023, p. 300), so a key is matched by its tonic. Holders still in the
//!   opening reading hold one unsettled reading of the key (decision 4), so their keys count as one.
//!
//! The options of an unsettled reading are joined only where their holders hold the same key, as the answers are.
//! Each key a reading's chord is named in, in each mode, answers the question once: a second label of the chord in
//! the same key, such as I beside V/IV, answers another question, of function, which the sources settle only by a
//! tendency (p. 257), and begins a reading of its own. A chord named in a key that its holder does not hold in play
//! is no answer of the question and stays a reading of its own.

use super::Sourced;
use super::answers::keys_at_moment;
use super::unsettled::unsettled_places;
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::Tpc;
use crate::theory::chord::Chord;
use crate::theory::key::Key;
use crate::theory::label::Label;
use std::collections::HashMap;

/// The key a holder holds, within which its readings may be one: the tonic of its key held, or none for every
/// holder still in the opening reading.
type Held = Option<Tpc>;

/// What makes readings answers to which key names one chord: the key held, the chord and the bass named.
type Question = (Held, Chord, Tpc);

/// Returns, for each reading offered, the place of the reading it belongs to, in the order the readings first
/// appear: the options of an unsettled reading and the answers to the open questions of one reading share a place.
/// Only readings whose holders hold the same key are joined, since a different key held is a different state.
pub fn reading_places(heard: &Heard, offered: &[Sourced]) -> Vec<usize> {
    let held: Vec<Option<Held>> = offered.iter().map(|(holder, ..)| key_held(heard, *holder)).collect();
    let mut readings = Readings::new(offered.len());
    let mut first_of_option: HashMap<(usize, Option<Held>), usize> = HashMap::new();
    for (index, &place) in unsettled_places(heard, offered).iter().enumerate() {
        let first = *first_of_option.entry((place, held[index])).or_insert(index);
        readings.join(index, first);
    }
    let mut answered: HashMap<(Question, Key), usize> = HashMap::new();
    let mut first_of: HashMap<(Question, usize), usize> = HashMap::new();
    for (index, (holder, label, source)) in offered.iter().enumerate() {
        if is_added_answer(source) {
            if let Some(reading) = reading_answered(offered, index) {
                readings.join(index, reading);
            }
            continue;
        }
        let Some(question) = key_question(heard, *holder, label) else { continue };
        let count = answered.entry((question, label.key)).or_default();
        let first = *first_of.entry((question, *count)).or_insert(index);
        *count += 1;
        readings.join(index, first);
    }
    readings.places()
}

/// The key held by a holder at the moment, as `Held`; none where its keys are not known.
fn key_held(heard: &Heard, holder: KeyHypothesisId) -> Option<Held> {
    keys_at_moment(heard, holder).map(|play| (!play.opening).then_some(play.established.tonic))
}

/// Whether a reading was added by the offering as another answer to a question of the reading before it.
fn is_added_answer(source: &str) -> bool {
    source.starts_with("open.") || source == "offer.common_chord_before_sign"
}

/// The reading whose open question an added answer answers: the last reading before it with the same holder that
/// the offering did not add as an answer.
fn reading_answered(offered: &[Sourced], index: usize) -> Option<usize> {
    let holder = offered[index].0;
    (0..index).rev().find(|&i| offered[i].0 == holder && !is_added_answer(offered[i].2))
}

/// Returns the question of which key names the chord of `label`, held by `holder`, where the key it is named in is
/// one its holder holds at the moment: the key held or a local tonic.
fn key_question(heard: &Heard, holder: KeyHypothesisId, label: &Label) -> Option<Question> {
    let play = keys_at_moment(heard, holder)?;
    let tonic = label.key.tonic;
    let in_play = tonic == play.established.tonic || play.locals.has_tonic(tonic);
    let held = (!play.opening).then_some(play.established.tonic);
    in_play.then_some((held, label.chord(), label.bass()))
}

/// The readings offered, joined into the readings a listener holds.
struct Readings {
    parent: Vec<usize>,
}

impl Readings {
    fn new(count: usize) -> Readings {
        Readings { parent: (0..count).collect() }
    }

    fn root(&self, mut index: usize) -> usize {
        while self.parent[index] != index {
            index = self.parent[index];
        }
        index
    }

    /// Joins two readings offered into one, kept under the earlier.
    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.root(one), self.root(other));
        let (first, second) = (one.min(other), one.max(other));
        self.parent[second] = first;
    }

    /// The place of each reading offered, numbered in the order the readings first appear.
    fn places(&self) -> Vec<usize> {
        let mut numbers: HashMap<usize, usize> = HashMap::new();
        (0..self.parent.len())
            .map(|index| {
                let next = numbers.len();
                *numbers.entry(self.root(index)).or_insert(next)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joined_readings_share_the_place_of_the_first() {
        let mut readings = Readings::new(4);
        readings.join(3, 1);
        assert_eq!(readings.places(), vec![0, 1, 2, 1]);
    }

    #[test]
    fn readings_joined_through_a_third_share_one_place() {
        let mut readings = Readings::new(3);
        readings.join(2, 1);
        readings.join(1, 0);
        assert_eq!(readings.places(), vec![0, 0, 0]);
    }
}
