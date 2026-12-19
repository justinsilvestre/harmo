//! The chord layer's hooks of a rule set.

use crate::engine::bass::{Bass, BassNote};
use crate::engine::chord::hooks::{BassFn, ChordHook, ProposeChordsFn};
use crate::rules::chord::proposal::Unproposed;
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;

/// The chord layer's hooks, grouped by kind, in rule order.
#[derive(Default)]
pub struct ChordRules {
    /// Each proposer with the values of its rule's parameters.
    pub proposers: Vec<(ProposeChordsFn, Box<[f64]>)>,
    /// The id of the rule of each proposer, in the same order.
    pub proposer_ids: Vec<&'static str>,
    pub bass: Vec<(BassFn, Box<[f64]>)>,
    pub bass_rival: Vec<(BassFn, Box<[f64]>)>,
}

impl ChordRules {
    pub fn add(&mut self, (hook, id): (ChordHook, &'static str), params: Box<[f64]>) {
        match hook {
            ChordHook::Propose(f) => {
                self.proposers.push((f, params));
                self.proposer_ids.push(id);
            }
            ChordHook::Bass(f) => self.bass.push((f, params)),
            ChordHook::BassRival(f) => self.bass_rival.push((f, params)),
        }
    }
    /// Returns the ids of the rules whose proposers offer `chord` for a segment opening on slice `index`, for the
    /// trace.
    pub fn proposers_of(&self, slices: &[Slice], index: usize, chord: Chord) -> Vec<&'static str> {
        let offers = |(propose, params): &&(ProposeChordsFn, Box<[f64]>)| {
            propose(slices, index, params).contains(&chord)
        };
        self.proposers.iter().zip(&self.proposer_ids).filter(|(f, _)| offers(f)).map(|(_, &id)| id).collect()
    }

    /// Returns, for each proposer that does not offer `chord` at slice `index`, its rule's id and the tests it fails,
    /// for the trace.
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

    /// Returns every chord that some proposer offers for a segment opening on slice `index`,
    /// in order and without repeats.
    pub fn propose(&self, slices: &[Slice], index: usize) -> Vec<Chord> {
        let mut chords: Vec<Chord> =
            self.proposers.iter().flat_map(|(propose, params)| propose(slices, index, params)).collect();
        chords.sort();
        chords.dedup();
        if crate::engine::search::listener::fires::is_on() {
            self.report_held_resolutions(slices, index, &chords);
        }
        chords
    }

    /// Prints each chord that the resolution proposer's test of the pitches held (`chord.propose_resolution.holds`)
    /// or of the notes that resolve (`listener_resolution_named`) keeps from being proposed at the slice, which no
    /// proposer proposes there now but the test of any two pitches, from every note that moves by step, would, as `FIRE resolution_held AT AT ROOT:THIRD:QUALITY` (`fires::print_chord`, with the chord's quality).
    fn report_held_resolutions(&self, slices: &[Slice], index: usize, chords: &[Chord]) {
        let proposers = self.proposers.iter().zip(&self.proposer_ids);
        let loose = |(&(propose, ref params), &id): (&(ProposeChordsFn, Box<[f64]>), &&str)| match id {
            "chord.propose_resolution" => {
                crate::rules::chord::proposal::loose_resolutions(slices, index, &[0.0])
            }
            _ => propose(slices, index, params),
        };
        let mut before: Vec<Chord> = proposers.flat_map(loose).collect();
        before.sort();
        before.dedup();
        for chord in before.into_iter().filter(|chord| !chords.contains(chord)) {
            let mut members = chord.members().map(crate::pitch::pitch_class);
            let (root, third) = (members.next().unwrap_or(0), members.next().unwrap_or(0));
            let at = slices[index].start;
            eprintln!("FIRE resolution_held {at} {at} {root}:{third}:{:?}", chord.quality);
        }
    }

    /// Returns a segment's bass evidence after the bass hooks, then the bass rival hooks,
    /// hear one more chord tone.
    pub fn hear_bass(&self, bass: Bass, note: &BassNote) -> Bass {
        let bass = self.bass.iter().fold(bass, |bass, (f, params)| f(bass, note, params));
        self.bass_rival.iter().fold(bass, |bass, (f, params)| f(bass, note, params))
    }
}
