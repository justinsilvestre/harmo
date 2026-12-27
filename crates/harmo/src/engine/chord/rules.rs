//! The chord layer's hooks of a rule set.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::chord::hooks::{BassFn, ChordHook, ProposeChordsFn};
use crate::rules::chord::proposal::{SuggestedBy, Unproposed};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// Which of the proposers of a rule set (`ChordRules::proposers`) offer a chord, one bit for each by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Proposers(u32);

impl Proposers {
    fn one(place: usize) -> Proposers {
        Proposers(1 << place)
    }

    fn and(self, other: Proposers) -> Proposers {
        Proposers(self.0 | other.0)
    }

    fn has(self, place: usize) -> bool {
        self.0 & 1 << place != 0
    }
}

/// The chord layer's hooks, grouped by kind, in rule order.
#[derive(Default)]
pub struct ChordRules {
    /// Each proposer with the values of its rule's parameters.
    pub proposers: Vec<(ProposeChordsFn, Box<[f64]>)>,
    /// The id of the rule of each proposer, in the same order.
    pub proposer_ids: Vec<&'static str>,
    pub bass: Vec<(BassFn, Box<[f64]>)>,
}

impl ChordRules {
    pub fn add(&mut self, (hook, id): (ChordHook, &'static str), params: Box<[f64]>) {
        match hook {
            ChordHook::Propose(f) => {
                self.proposers.push((f, params));
                self.proposer_ids.push(id);
            }
            ChordHook::Bass(f) => self.bass.push((f, params)),
        }
    }

    /// Returns every chord that some proposer offers for a segment opening on slice `index`, with the proposers that
    /// offer it, in order and without repeats.
    pub fn propose(&self, slices: &[Slice], index: usize) -> Vec<(Chord, Proposers)> {
        let offered = |(place, (propose, params)): (usize, &(ProposeChordsFn, Box<[f64]>))| {
            propose(slices, index, params).into_iter().map(move |(chord, _)| (chord, Proposers::one(place)))
        };
        let mut chords: Vec<(Chord, Proposers)> =
            self.proposers.iter().enumerate().flat_map(offered).collect();
        chords.sort_by_key(|(chord, _)| *chord);
        chords.dedup_by(|(chord, by), (kept, all)| {
            let is_same = chord == kept;
            if is_same {
                *all = all.and(*by);
            }
            is_same
        });
        chords
    }

    /// Returns the notes that suggest a chord for a segment opening on slice `index`, for each proposer that offers it, with the
    /// id of its rule. The search keeps only which proposers offer a chord (`propose`); this has them propose again.
    pub fn suggested_by(
        &self,
        slices: &[Slice],
        index: usize,
        chord: Chord,
    ) -> Vec<(&'static str, SuggestedBy)> {
        let by = |((propose, params), &id): (&(ProposeChordsFn, Box<[f64]>), &&'static str)| {
            let mut proposed = propose(slices, index, params).into_iter();
            Some((id, proposed.find(|(other, _)| *other == chord)?.1))
        };
        self.proposers.iter().zip(&self.proposer_ids).filter_map(by).collect()
    }

    /// Returns the ids of the rules of the proposers given, in rule order.
    pub fn ids_of(&self, by: Proposers) -> Vec<&'static str> {
        let ids = self.proposer_ids.iter().enumerate();
        ids.filter(|(place, _)| by.has(*place)).map(|(_, &id)| id).collect()
    }

    /// Returns, for the proposer of any two pitches and that of a beat's resolutions, where it does not offer `chord` at
    /// slice `index`, its rule's id and the tests it fails, for the trace.
    pub fn unproposed(
        &self,
        slices: &[Slice],
        index: usize,
        chord: Chord,
    ) -> Vec<(&'static str, Vec<Unproposed>)> {
        let resolution = self.proposer_ids.iter().position(|&id| id == "chord.propose_resolution");
        let params = resolution.map_or(&[0.0][..], |at| &self.proposers[at].1[..]);
        crate::rules::chord::proposal::unproposed(slices, index, chord, params)
    }

    /// Prints each chord that the resolution proposer's test of the pitches held (`chord.propose_resolution.holds`)
    /// keeps from being proposed at the slice, which no proposer proposes there now but the test of any two pitches
    /// would, as `FIRE resolution_held AT AT ROOT:THIRD:QUALITY` (`fires::print_chord`, with the chord's quality).
    pub fn report_held_resolutions(&self, slices: &[Slice], index: usize, chords: &[(Chord, Proposers)]) {
        let proposers = self.proposers.iter().zip(&self.proposer_ids);
        let loose = |(&(propose, ref params), &id): (&(ProposeChordsFn, Box<[f64]>), &&str)| match id {
            "chord.propose_resolution" => {
                crate::rules::chord::proposal::propose_resolutions(slices, index, &[0.0])
            }
            _ => propose(slices, index, params),
        };
        let mut before: Vec<Chord> = proposers.flat_map(loose).map(|(chord, _)| chord).collect();
        before.sort();
        before.dedup();
        for chord in before.into_iter().filter(|chord| !chords.iter().any(|(proposed, _)| proposed == chord))
        {
            let mut members = chord.members().map(crate::pitch::pitch_class);
            let (root, third) = (members.next().unwrap_or(0), members.next().unwrap_or(0));
            let at = slices[index].start;
            eprintln!("FIRE resolution_held {at} {at} {root}:{third}:{:?}", chord.quality);
        }
    }

    /// Returns a segment's bass evidence after the bass hooks hear one more chord tone of its first slice.
    pub fn hear_bass(&self, bass: Bass, note: &BassNote) -> Bass {
        self.bass.iter().fold(bass, |bass, (f, params)| f(bass, note, params))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::search::fixture::at_each_slice;
    use crate::theory::chord::QUALITIES;

    #[test]
    fn a_proposer_fails_a_test_exactly_where_it_does_not_offer_the_chord() {
        at_each_slice(|moment, _, rules| {
            let (slices, index) = (moment.slices, moment.index);
            let proposed = rules.chord.propose(slices, index);
            let chords = (-12..=12).flat_map(|root| QUALITIES.map(|quality| Chord::new(root, quality)));
            for chord in chords {
                let by = proposed.iter().find(|(offered, _)| *offered == chord);
                let by = by.map(|(_, by)| rules.chord.ids_of(*by)).unwrap_or_default();
                let misses = rules.chord.unproposed(slices, index, chord);
                for id in ["chord.propose_templates", "chord.propose_resolution"] {
                    let missed = misses.iter().find(|(missed, _)| *missed == id);
                    assert_eq!(by.contains(&id), missed.is_none(), "{id}, {chord:?} at slice {index}");
                    assert!(missed.is_none_or(|(_, tests)| !tests.is_empty()));
                }
            }
        });
    }
}
