//! Counts the frames under missed chords (see `missed_chord`) and what the beam holds of them,
//! split by whether the reading ranked first at the end has the key right.

use crate::differences::bass_change_sites::{BassSiteTally, tally_bass_sites};
use crate::differences::error_kind::ErrorKind;
use crate::differences::missed_chord::beam::{BeamFinding, examine_frame};
use crate::differences::missed_chord::counts::{AbsenceTally, EvidenceTally, HoldTally, merge_sums};
use crate::differences::missed_chord::onset::{OnsetTally, onset_features};
use crate::differences::missed_chord::{MissedChord, find_missed_chords};
use crate::differences::piece::context::PieceContext;
use crate::runner::EvalConfig;
use harmo::engine::ruleset::RuleSet;
use serde::Serialize;
use std::collections::BTreeMap;

/// The upper bounds, in quarter notes, of the length bands of missed chords:
/// an eighth, a quarter and a half note; longer chords fall in a fourth band.
pub const LENGTH_BANDS: [f64; 3] = [0.5, 1.0, 2.0];

/// Missed chords with the key right and wrong, as the reading ranked first at the end has it at each frame.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MissedTally {
    pub key_right: MissedSide,
    pub key_wrong: MissedSide,
    /// Missed chords again, by the metric level of their onset.
    pub levels: [MissedSide; 5],
    /// Both sides of the bass's moves on a beat, by metric level (see `bass_change_sites`).
    pub bass_sites: [BassSiteTally; 5],
}

/// Missed chords and their frames on one side of the key split.
/// A chord is counted on the side of its first frame.
#[derive(Clone, Debug, Default, Serialize)]
pub struct MissedSide {
    pub chords: u64,
    pub frames: u64,
    /// Chords by length, in the bands of `LENGTH_BANDS` and longer.
    pub lengths: [u64; 4],
    /// Frames by the error kind they keep.
    pub kinds: BTreeMap<String, u64>,
    /// The beam two quarter notes later, from which readings are offered.
    pub offer: HoldTally,
    /// The beam at the frame's own slice.
    pub own: HoldTally,
    /// Frames whose analyst chord is among the chords offered by layer.
    pub offered: u64,
    /// Why the analyst's chord is missing from the offer beam.
    pub absent: AbsenceTally,
    /// Which rules hold the analyst's chord behind the best hypothesis of the offer beam.
    pub evidence: EvidenceTally,
    /// What sounds at the chords' onsets and what the reading ranked first at the end holds there.
    pub onset: OnsetTally,
}

/// Finds the piece's missed chords and tallies what the beam holds at each of their frames.
pub fn tally_missed_chords(
    context: &PieceContext,
    kinds: &[Option<ErrorKind>],
    rules: &RuleSet,
    config: &EvalConfig,
) -> MissedTally {
    let main = context.main_frames();
    let missed = find_missed_chords(main, &context.top, |f| !context.is_disagreement(f));
    let mut tally = MissedTally { bass_sites: tally_bass_sites(context), ..Default::default() };
    for chord in &missed {
        let features = onset_features(context, chord.onset);
        let level = context.piece.slices[context.frame_slices[chord.onset]].metric_level as usize;
        tally.side(context, chord.frames[0]).add_chord(chord);
        tally.levels[level].add_chord(chord);
        if let Some(features) = &features {
            tally.side(context, chord.frames[0]).onset.add(features);
            tally.levels[level].onset.add(features);
        }
        let mut last: Option<(usize, BeamFinding)> = None;
        for &frame in &chord.frames {
            let reuse = last.as_ref().is_some_and(|(f, _)| same_reading(context, *f, frame));
            if !reuse {
                last = Some((frame, examine_frame(context, (frame, chord.onset), rules, config)));
            }
            let finding = &last.as_ref().expect("examined").1;
            let kind = kinds[frame].map_or("right".to_string(), ErrorKind::name);
            tally.side(context, frame).add_frame(kind.clone(), finding, rules);
            tally.levels[level].add_frame(kind, finding, rules);
        }
    }
    tally
}

/// Reports whether two frames share their slice and the analyst's label, and so their finding.
fn same_reading(context: &PieceContext, a: usize, b: usize) -> bool {
    context.frame_slices[a] == context.frame_slices[b] && context.main_frames()[a] == context.main_frames()[b]
}

impl MissedTally {
    fn side(&mut self, context: &PieceContext, frame: usize) -> &mut MissedSide {
        let key = |labels: &[Option<harmo::theory::label::Label>]| labels[frame].map(|l| l.key);
        if key(context.main_frames()) == key(&context.top) {
            &mut self.key_right
        } else {
            &mut self.key_wrong
        }
    }

    pub fn merge(&mut self, other: &MissedTally) {
        self.key_right.merge(&other.key_right);
        self.key_wrong.merge(&other.key_wrong);
        (0..5).for_each(|level| self.levels[level].merge(&other.levels[level]));
        (0..5).for_each(|level| self.bass_sites[level].merge(&other.bass_sites[level]));
    }

    /// Both sides together.
    pub fn total(&self) -> MissedSide {
        let mut total = self.key_right.clone();
        total.merge(&self.key_wrong);
        total
    }
}

impl MissedSide {
    fn add_chord(&mut self, chord: &MissedChord) {
        self.chords += 1;
        let band = LENGTH_BANDS.iter().position(|&bound| chord.length() <= bound + 1e-6);
        self.lengths[band.unwrap_or(LENGTH_BANDS.len())] += 1;
    }

    fn add_frame(&mut self, kind: String, finding: &BeamFinding, rules: &RuleSet) {
        self.frames += 1;
        *self.kinds.entry(kind).or_default() += 1;
        self.offer.add(&finding.offer);
        self.own.add(&finding.own);
        self.offered += finding.offered as u64;
        if let Some(reason) = finding.absence {
            self.absent.add(reason);
        }
        if let Some(rank) = finding.offer.chord.filter(|_| !finding.evidence.is_empty()) {
            self.evidence.add(rank, finding, rules);
        }
    }

    pub fn merge(&mut self, other: &MissedSide) {
        self.chords += other.chords;
        self.frames += other.frames;
        (0..4).for_each(|band| self.lengths[band] += other.lengths[band]);
        merge_sums(&mut self.kinds, &other.kinds);
        self.offer.merge(&other.offer);
        self.own.merge(&other.own);
        self.offered += other.offered;
        self.absent.merge(&other.absent);
        self.evidence.merge(&other.evidence);
        self.onset.merge(&other.onset);
    }
}
