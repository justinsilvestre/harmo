//! Parents chosen by the state each history leaves for what follows (see `search::onward`), with no score cut:
//! a new reading opens after every history that admits it, once for each state they leave. Histories that leave
//! the same state share the new segment: it opens after the one that leads into it best, and the others are kept
//! as branches of its past (see `merged`), each with how much less well it led in.

use crate::engine::merged::Merged;
use crate::engine::model::{ChordHypothesisId, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::parents::Level;
use crate::engine::ruleset::RuleSet;
use crate::engine::search::exits::{Exits, Predecessor, best_of};
use crate::engine::search::onward::onward_state;
use crate::engine::search::proposals::{LayerScores, Opening};
use crate::engine::search::segment_extension::held_bass_after;
use crate::memory::key::KeyHeld;
use crate::rules::key::sign::{has_lapsed, returns_to_key_before, sign_of};
use std::collections::HashMap;

impl Exits {
    /// Finds the parents of a new reading, one for each state left by the histories that admit it,
    /// each with the other histories that leave its state as branches, best first.
    pub fn parents_by_state(
        &self,
        opening: &Opening,
        chord: crate::theory::chord::Chord,
        moment: &Moment,
        (rules, signs): (&RuleSet, Option<f64>),
    ) -> Vec<(Predecessor, Vec<Merged>)> {
        let scored: Vec<Predecessor> = (0..self.keys.len())
            .map(|p| match signs.is_some_and(|lapse| !self.has_sign(p, opening, (moment, lapse))) {
                true => Predecessor { exit: p, score: LayerScores::BARRED, level: Level::Beam },
                false => self.lead_in(p, opening, moment, rules),
            })
            .collect();
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let mut index: HashMap<u64, usize> = HashMap::new();
        for position in (0..self.keys.len()).filter(|&p| scored[p].score.total().is_finite()) {
            let state = self.state_after(position, opening, chord, moment);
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

    /// Reports whether a sign in the notes brings the opening's key into play after the history of one exit, and
    /// the key held has not left play: by the music going on in the key before it, or, with a `lapse` above zero,
    /// by a tonicization heard for longer than `lapse` quarter notes.
    fn has_sign(&self, position: usize, opening: &Opening, (moment, lapse): (&Moment, f64)) -> bool {
        let exit = &self.keys[position];
        let held = exit.memory.map(|memory| memory.held.key);
        let now = moment.slice().start;
        let left = |held: &KeyHeld| {
            let stays = opening.reading.function.key == held.key;
            returns_to_key_before(held, &opening.reading)
                || stays && lapse > 0.0 && has_lapsed(held, now, lapse)
        };
        if exit.memory.is_some_and(|memory| left(&memory.held)) {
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

    /// Returns the state that the history of one exit leaves once the opening's reading opens after it.
    fn state_after(
        &self,
        position: usize,
        opening: &Opening,
        chord: crate::theory::chord::Chord,
        moment: &Moment,
    ) -> u64 {
        let exit = &self.keys[position];
        let (Some(segment), Some(memory)) = (exit.segment.as_ref(), exit.memory.as_ref()) else { return 0 };
        let chord_hypothesis = self.chords[exit.chord_exit].chord_hypothesis;
        let held_bass = (chord_hypothesis != ChordHypothesisId::NONE)
            .then(|| held_bass_after(&moment.layers.chord.get(chord_hypothesis).unit, chord, moment))
            .flatten();
        onward_state(moment, (segment, memory), &opening.reading, held_bass)
    }
}
