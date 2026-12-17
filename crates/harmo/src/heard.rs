//! What the listener has heard at a moment, which is all that the readers after the search are given.
//!
//! The search ranks hypotheses slice by slice, so its beam after a slice was built from the music up to
//! that slice. The readers that run after it (the cadence detector, the phrase reader, key changes,
//! offered readings and what is held at each moment) work moment by moment, and each moment hands them a
//! `Heard`: the slices up to the moment and those that begin within the lag after it, the beams after
//! them, and the hypotheses those beams hold. Nothing later can be reached through it. The settled
//! reading, ranked once the whole piece has been heard, is `Analysis::settled`, which only reports that
//! may use hindsight read.

use crate::engine::finding::Finding;
use crate::engine::history::segment_at;
use crate::engine::key::contexts::KeyHistory;
use crate::engine::layers::ranking::Ranking;
use crate::engine::merged::MergedHearings;
use crate::engine::model::{Function, KeyHypothesisId, KeySegment};
use crate::engine::path::{SegmentReading, segment_covering, segments_ending_after, segments_of};
use crate::engine::ruleset::RuleSet;
use crate::engine::search::{Analysis, TurnBass};
use crate::engine::trace::difference::{RuleDifference, trace_difference};
use crate::engine::trace::{Contribution, trace_findings, trace_segment};
use crate::memory::bass::BassMemory;
use crate::memory::key::KeyMemory;
use crate::memory::key::play::KeysNow;
use crate::offers::offer::pool::SharedPools;
use crate::readers::phrase::melody::MelodyNote;
use crate::score::model::Measure;
use crate::score::model::Offset;
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::label::Label;

/// The music and analysis heard at the moment of slice `now`: the slices up to the last one that begins
/// within the lag after it, and the search's beams after them.
#[derive(Clone, Copy)]
pub struct Heard<'a> {
    analysis: &'a Analysis,
    slices: &'a [Slice],
    /// The slices the search read, which only `trace` and `trace_difference` pass on, so that they score
    /// each rule again as the search scored it (see `trace`).
    searched: &'a [Slice],
    now: usize,
    /// Whether the last slice heard ends the piece, so that the listener knows the music to be over.
    is_over: bool,
    /// One past the last key hypothesis stored by the last slice heard.
    stored: u32,
    /// When the last slice heard ends.
    end: f64,
    /// The melody notes begun by then (see `with_score` and `with_bars`), as the score writes them.
    melody: &'a [MelodyNote],
    /// The bars begun by then (see `with_score` and `with_bars`).
    bars: &'a [Measure],
}

impl<'a> Heard<'a> {
    /// Returns what has been heard at slice `now` once `lag` quarter notes more have begun.
    pub fn at(analysis: &'a Analysis, slices: &'a [Slice], now: usize, lag: f64) -> Heard<'a> {
        Heard::through(analysis, slices, now, lagged_slice(slices, now, lag))
    }

    /// Returns what has been heard at slice `now` once slice `last` has sounded.
    pub fn through(analysis: &'a Analysis, slices: &'a [Slice], now: usize, last: usize) -> Heard<'a> {
        let key = &analysis.layers.key;
        let stored = key.slice_starts.get(last + 1).copied().unwrap_or(key.hypotheses.len() as u32);
        let is_over = last + 1 == slices.len();
        let end = slices.get(last + 1).map_or(slices[last].start + slices[last].duration, |next| next.start);
        let (melody, bars) = (&[][..], &[][..]);
        Heard {
            analysis,
            slices: &slices[..=last],
            searched: slices,
            now,
            is_over,
            stored,
            end,
            melody,
            bars,
        }
    }

    /// Returns what had been heard at the same moment once only `lag` quarter notes more had begun,
    /// which is never more than has been heard now.
    pub fn earlier(&self, lag: f64) -> Heard<'a> {
        let last = lagged_slice(self.searched, self.now, lag).min(self.last());
        Heard { melody: &[], bars: &[], ..Heard::through(self.analysis, self.searched, self.now, last) }
    }

    /// Returns what has been heard at each slice in turn, `lag` quarter notes after it begins.
    pub fn moments(analysis: &'a Analysis, slices: &'a [Slice], lag: f64) -> impl Iterator<Item = Heard<'a>> {
        (0..slices.len()).map(move |now| Heard::at(analysis, slices, now, lag))
    }

    /// Adds the score's bars, of which only those begun by the end of the last slice heard are kept.
    pub fn with_bars(self, bars: &'a [Measure]) -> Heard<'a> {
        Heard { bars: &bars[..bars.partition_point(|bar| self.is_begun(bar.start))], ..self }
    }

    /// Adds the score's melody and bars, of which only those begun by the end of the last slice heard are kept.
    pub fn with_score(self, melody: &'a [MelodyNote], bars: &'a [Measure]) -> Heard<'a> {
        let melody = &melody[..melody.partition_point(|note| self.is_begun(note.onset))];
        Heard { melody, ..self.with_bars(bars) }
    }

    fn is_begun(&self, start: f64) -> bool {
        start < self.end - 1e-6
    }

    /// The melody notes begun so far, in order. A note still sounding is cut off at the end of the music heard.
    pub fn melody_note(&self, index: usize) -> Option<MelodyNote> {
        let note = *self.melody.get(index)?;
        let is_cut = note.onset + note.duration > self.end;
        Some(if is_cut { MelodyNote { duration: self.end - note.onset, ..note } } else { note })
    }

    /// The phrase (see `Slice::phrase`) of the music that begins where the music heard ends, which counts
    /// the fermatas whose notes have been released by then; none once the piece is over.
    pub fn next_phrase(&self) -> Option<usize> {
        (!self.is_over).then(|| self.searched[self.slices.len()].phrase)
    }

    /// The bars begun so far, each with its written length.
    pub fn bars(&self) -> &'a [Measure] {
        self.bars
    }

    /// The offering pools built last for the analysis heard, shared by the readers of a moment.
    pub fn shared_pools(&self) -> &'a SharedPools {
        &self.analysis.offer_pools
    }

    /// What decides the music heard: the slices read (by address), the slice of the moment and the last slice heard.
    pub fn identity(&self) -> (usize, usize, usize) {
        (self.searched.as_ptr() as usize, self.now, self.last())
    }

    /// The slice of the moment.
    pub fn now(&self) -> usize {
        self.now
    }

    /// The slices heard, up to the last that has begun.
    pub fn slices(&self) -> &'a [Slice] {
        self.slices
    }

    /// The last slice heard.
    pub fn last(&self) -> usize {
        self.slices.len() - 1
    }

    /// When the last slice heard ends.
    pub fn end(&self) -> f64 {
        self.end
    }

    /// Returns whether the music is over: the last slice heard ends the piece.
    pub fn is_over(&self) -> bool {
        self.is_over
    }

    /// Returns the beam after slice `after`, best first, which must have been heard.
    pub fn beam(&self, after: usize) -> Option<Ranking<Function>> {
        self.analysis.layers.key.ranking(self.checked(after))
    }

    /// Returns the hypotheses held beside the beam after slice `after` at another level of detail.
    pub fn detail(&self, after: usize) -> Option<Ranking<Function>> {
        self.analysis.layers.key.detail(self.checked(after))
    }

    /// Returns what the listener holds as the bass at slice `at`, which must have been heard.
    pub fn bass_memory(&self, at: usize) -> Option<BassMemory> {
        self.analysis.layers.bass.get(self.checked(at)).copied()
    }

    /// Returns the first note of the turn of a figure heard as the bass at the moment, and whether it is the only
    /// bass heard there, where `Config::turn_bass` is set (docs/design/listener-state.md, decision 35).
    pub fn turn_bass(&self) -> Option<(SliceNote, bool)> {
        let is_alone = match self.analysis.turn_bass {
            TurnBass::Off => return None,
            TurnBass::BesideLowest => false,
            TurnBass::Alone => true,
        };
        let texture = self.analysis.texture.as_ref()?;
        Some((texture.turn_bass(self.slices, self.now, self.last())?, is_alone))
    }

    /// Returns the beam after the last slice heard.
    pub fn latest_beam(&self) -> Option<Ranking<Function>> {
        self.beam(self.last())
    }

    /// Returns the hypothesis whose reading is held after slice `at`: the best of the beam after it, or,
    /// once the piece is over, the hypothesis ranked first at the end.
    pub fn held_after(&self, at: usize) -> Option<KeyHypothesisId> {
        let is_end = self.is_over && at == self.last();
        let top = self.analysis.settled.first().map(|&(hypothesis, _)| hypothesis).filter(|_| is_end);
        top.or_else(|| self.beam(at)?.first())
    }

    /// The segments of the reading held after the slice heard now (see `held_after`).
    pub fn held_reading(&self) -> Vec<SegmentReading> {
        self.held_after(self.now).map_or(vec![], |hypothesis| self.segments_of(hypothesis))
    }

    /// The hearings that the search recorded as merged where new segments began (see `merged`).
    pub fn merged(&self) -> &'a MergedHearings {
        &self.analysis.layers.merged
    }
    /// The hypothesis that a hypothesis heard extends or opens after, or `KeyHypothesisId::NONE`.
    pub fn parent_of(&self, hypothesis: KeyHypothesisId) -> KeyHypothesisId {
        self.analysis.layers.key.get(self.stored(hypothesis)).parent
    }

    /// The last hypothesis of the segment before a hypothesis heard's, or `NONE`: its parent where it opens a segment.
    pub fn previous_of(&self, hypothesis: KeyHypothesisId) -> KeyHypothesisId {
        self.analysis.layers.key.get(self.stored(hypothesis)).previous
    }

    /// The slice at which a hypothesis heard was stored.
    pub fn slice_of(&self, hypothesis: KeyHypothesisId) -> usize {
        let starts = &self.analysis.layers.key.slice_starts;
        starts.partition_point(|&start| start <= self.stored(hypothesis).0).saturating_sub(1)
    }

    /// The keys in play at a hypothesis heard's slice, where the search that holds a listener state worked them out.
    pub fn keys_in_play(&self, hypothesis: KeyHypothesisId) -> Option<KeysNow> {
        self.analysis.layers.key_memory.keys_now(self.stored(hypothesis))
    }

    /// The first key hypothesis stored after slice `at`.
    pub fn first_stored_after(&self, at: usize) -> u32 {
        let key = &self.analysis.layers.key;
        key.slice_starts.get(at + 1).copied().unwrap_or(self.stored).min(self.stored)
    }

    /// The score of the interpretation that ends in a hypothesis heard.
    #[track_caller]
    pub fn score(&self, hypothesis: KeyHypothesisId) -> f32 {
        crate::engine::unscored::touched("history score");
        self.analysis.layers.score(self.stored(hypothesis))
    }

    /// The segment that a hypothesis heard ends in.
    pub fn segment(&self, hypothesis: KeyHypothesisId) -> KeySegment {
        self.analysis.layers.segment(self.stored(hypothesis))
    }

    /// The last hypothesis of each segment on the path to `last`, from `last` back to the first segment.
    pub fn path_back(&self, last: KeyHypothesisId) -> impl Iterator<Item = KeyHypothesisId> + 'a {
        self.analysis.layers.key.path_back(self.stored(last))
    }

    /// The segments of a hypothesis heard, in time order.
    pub fn segments_of(&self, hypothesis: KeyHypothesisId) -> Vec<SegmentReading> {
        segments_of(self.analysis, self.slices, self.stored(hypothesis))
    }

    /// The segments of a hypothesis heard that end after `after`, in time order.
    pub fn segments_ending_after(&self, hypothesis: KeyHypothesisId, after: Offset) -> Vec<SegmentReading> {
        segments_ending_after(&self.analysis.layers, self.slices, self.stored(hypothesis), after)
    }

    /// The segment of a hypothesis heard that covers slice `at`.
    pub fn segment_covering(&self, hypothesis: KeyHypothesisId, at: usize) -> Option<SegmentReading> {
        segment_covering(self.analysis, self.slices, self.stored(hypothesis), at)
    }

    /// The segment of a hypothesis heard that covers slice `at`, as the key layer reads it.
    pub fn segment_at(&self, hypothesis: KeyHypothesisId, at: usize) -> Option<KeySegment> {
        segment_at(self.analysis, self.stored(hypothesis), at)
    }

    /// The label that a hypothesis heard gives slice `at`.
    pub fn reading_at(&self, hypothesis: KeyHypothesisId, at: usize) -> Option<Label> {
        self.segment_at(hypothesis, at).map(|segment| segment.label())
    }

    /// What the hypothesis of a segment heard remembered as the segment's chord arrived, once the segment
    /// before it closed; none for the piece's first segment.
    pub fn remembered(&self, segment: &SegmentReading) -> Option<KeyMemory> {
        let layers = &self.analysis.layers;
        let previous = layers.key.get(self.stored(segment.hypothesis)).previous;
        let is_first = previous == KeyHypothesisId::NONE;
        (!is_first).then(|| KeyHistory::new(layers, self.slices, previous).remembered())
    }

    /// Each rule's contribution to a segment of a hypothesis heard, as the search scored it. The search
    /// gave its rules the whole score, and each rule keeps to the music up to two quarter notes past the
    /// slice it scores, so a trace scores them again on the same slices.
    pub fn trace(&self, rules: &RuleSet, segment: &SegmentReading) -> Vec<Contribution> {
        self.stored(segment.hypothesis);
        trace_segment(self.analysis, self.searched, rules, segment)
    }

    /// What the rules that report findings found in a segment of a hypothesis heard by now (see `trace`).
    pub fn findings(&self, rules: &RuleSet, segment: &SegmentReading) -> Vec<Finding> {
        let last = self.stored(segment.hypothesis);
        trace_findings(&self.analysis.layers, (self.searched, segment.slices), rules, last)
    }

    /// The rules that score two hypotheses heard differently, and when their readings parted, from their
    /// traces (see `trace`).
    pub fn trace_difference(
        &self,
        rules: &RuleSet,
        (first, second): (KeyHypothesisId, KeyHypothesisId),
    ) -> (Vec<RuleDifference>, Option<f64>) {
        let pair = (self.stored(first), self.stored(second));
        trace_difference(self.analysis, self.searched, rules, pair)
    }

    fn checked(&self, slice: usize) -> usize {
        assert!(slice < self.slices.len(), "slice {slice} has not been heard by slice {}", self.last());
        slice
    }

    fn stored(&self, hypothesis: KeyHypothesisId) -> KeyHypothesisId {
        let is_heard = hypothesis.0 < self.stored || hypothesis == KeyHypothesisId::NONE;
        assert!(is_heard, "hypothesis {hypothesis:?} has not been heard by slice {}", self.last());
        hypothesis
    }
}

/// Returns the last slice that begins within `lag` quarter notes of the slice `at`.
pub fn lagged_slice(slices: &[Slice], at: usize, lag: f64) -> usize {
    let horizon = slices[at].start + lag;
    let later = slices[at..].partition_point(|s| s.start <= horizon + 1e-6);
    at + later.saturating_sub(1)
}
