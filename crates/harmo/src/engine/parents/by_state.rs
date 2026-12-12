//! Parents chosen by the state each history leaves for what follows (see `search::onward`), with no score cut:
//! a new reading opens after every history that admits it, once for each state they leave. Histories that leave
//! the same state share the new segment: it opens after the one that leads into it best, and the others are kept
//! as branches of its past (see `merged`), each with how much less well it led in.

use crate::engine::merged::Merged;
use crate::engine::model::KeySegment;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::parents::Level;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::Config;
use crate::engine::search::cloud::may_open;
use crate::engine::search::exits::{Exits, Predecessor, best_of};
use crate::engine::search::listener::state::state_of;
use crate::engine::search::onward::{Readers, onward_state};
use crate::engine::search::proposals::{LayerScores, Opening};
use crate::engine::search::segment_extension::held_bass_after;
use crate::memory::key::KeyMemory;
use crate::rules::key::opening::holds_notes;
use crate::rules::key::sign::{returns_to_key_before, sign_of};
use crate::theory::diatonic::is_diatonic;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Reports whether a reading goes back to the key before a key in play, in the search that holds a listener
/// state: the history holds the key in play, unconfirmed, and the chord is one the key before has and the key
/// in play lacks, which ends the key in play's span (Kostka, Payne and Almén 2023, pp. 256, 304).
pub(crate) fn listener_returns(memory: &KeyMemory, next: &crate::engine::model::Reading) -> bool {
    let (play, held) = (memory.play, memory.held.key);
    let is_back = play.in_play == Some(held) && next.function.key == play.established;
    is_back && is_diatonic(next.chord, play.established) && !is_diatonic(next.chord, held)
}

impl Exits {
    /// Finds the parents of a new reading, one for each state left by the histories that admit it,
    /// each with the other histories that leave its state as branches, best first.
    pub fn parents_by_state(
        &self,
        opening: &Opening,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
        (rules, config): (&RuleSet, &Config),
    ) -> Vec<(Predecessor, Vec<Merged>)> {
        let readers = Readers::of(rules);
        let (needs_sign, listener) = (config.key_entry_sign, config.listener_state);
        let may_open = |p: usize| {
            let exit = &self.keys[p];
            let marks = moment.layers.cloud.get(exit.hypothesis.0 as usize).copied().unwrap_or(0);
            may_open(marks, exit.segment.map(|s| s.function.key), opening.reading.function.key)
        };
        let scored: Vec<Predecessor> = (0..self.keys.len())
            .map(|p| match !may_open(p) || (needs_sign && !self.has_sign(p, opening, (moment, listener))) {
                true => Predecessor { exit: p, score: LayerScores::BARRED, level: Level::Beam },
                false => self.lead_in(p, opening, moment, rules),
            })
            .collect();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut index: HashMap<u64, usize> = HashMap::new();
        for position in (0..self.keys.len()).filter(|&p| scored[p].score.total().is_finite()) {
            let state = match listener {
                true => self.listener_state_after(position, opening, opened, moment),
                false => self.state_after(position, opening, opened.chord, (moment, &readers)),
            };
            let group = *index.entry(state).or_insert_with(|| {
                groups.push(Vec::new());
                groups.len() - 1
            });
            groups[group].push(position);
        }
        let follows = |p: &Predecessor| self.chords[self.keys[p.exit].chord_exit].follows_bass;
        let branches = |group: Vec<usize>| {
            let best = best_of(&scored, &mut group.iter().copied(), &follows).expect("a group has members");
            let total = scored[best].score.total();
            let mut merged: Vec<Merged> = group
                .into_iter()
                .filter(|&p| p != best && self.keys[p].hypothesis != KeyHypothesisId::NONE)
                .map(|p| Merged {
                    hypothesis: self.keys[p].hypothesis,
                    deficit: total - scored[p].score.total(),
                })
                .collect();
            merged.sort_by(|a, b| a.deficit.total_cmp(&b.deficit));
            (Predecessor { level: Level::Beam, ..scored[best] }, merged)
        };
        groups.into_iter().map(branches).collect()
    }

    /// Reports whether a sign in the notes brings the opening's key into play after the history of one exit.
    /// In the search that holds a listener state, before any key is held the keys whose scale holds the notes
    /// are in play (`rules::key::opening`), and the key before a key in play comes back where the music goes on
    /// in it (`listener_returns`).
    pub(crate) fn has_sign(
        &self,
        position: usize,
        opening: &Opening,
        (moment, listener): (&Moment, bool),
    ) -> bool {
        let exit = &self.keys[position];
        let held = exit.memory.map(|memory| memory.held.key);
        if listener && held.is_none() {
            return holds_notes(opening.reading.function.key, moment.slice());
        }
        if listener && exit.memory.is_some_and(|memory| listener_returns(&memory, &opening.reading)) {
            return true;
        }
        if exit.memory.is_some_and(|memory| returns_to_key_before(&memory.held, &opening.reading)) {
            return false;
        }
        sign_of(
            held,
            exit.segment.map(|s| s.reading()),
            (&opening.reading, opening.bass),
            (moment.slices, moment.index),
        )
        .is_some()
    }

    /// Returns the listener state that the history of one exit leaves once the opening's reading opens after it
    /// (see `search::listener::state`).
    pub(crate) fn listener_state_after(
        &self,
        position: usize,
        opening: &Opening,
        opened: &crate::engine::model::ChordSegment,
        moment: &Moment,
    ) -> u64 {
        let exit = &self.keys[position];
        let Some(memory) = exit.memory.as_ref() else { return 0 };
        let chord_hypothesis = self.chords[exit.chord_exit].chord_hypothesis;
        let mut segment = KeySegment { heard: *opened, function: opening.reading.function };
        segment.heard.held_bass = (chord_hypothesis != ChordHypothesisId::NONE)
            .then(|| held_bass_after(&moment.layers.chord.get(chord_hypothesis).unit, opened.chord, moment))
            .flatten();
        let memory = memory.entering(opening.reading.function.key, moment.index as u32);
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        state_of(&segment, &memory, moment.slices).0.hash(&mut hasher);
        hasher.finish()
    }

    /// Returns the state that the history of one exit leaves once the opening's reading opens after it.
    pub(crate) fn state_after(
        &self,
        position: usize,
        opening: &Opening,
        chord: crate::theory::chord::Chord,
        (moment, readers): (&Moment, &Readers),
    ) -> u64 {
        let exit = &self.keys[position];
        let (Some(segment), Some(memory)) = (exit.segment.as_ref(), exit.memory.as_ref()) else { return 0 };
        let chord_hypothesis = self.chords[exit.chord_exit].chord_hypothesis;
        let held_bass = (chord_hypothesis != ChordHypothesisId::NONE)
            .then(|| held_bass_after(&moment.layers.chord.get(chord_hypothesis).unit, chord, moment))
            .flatten();
        onward_state((moment, readers), (segment, memory), &opening.reading, held_bass)
    }
}
