//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::decision::{Passed, Reason, fails, found};
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::change::states_rootless;
use crate::rules::chord::condition::{RuledBy, all_ruling, hear};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::rules::chord::line::{line_heard, may_imply};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// What the chord conditions found at a slice.
pub struct ChordsHeard {
    /// For each chord hypothesis proposed, why the notes rule it out, if they do.
    pub ruled: Vec<Option<RuledBy>>,
    /// Where the notes state no chord, the pitch classes of the line since its implied harmony came into play
    /// (`line_heard`).
    pub line: Option<u16>,
    /// The kinds of entry test that have kept a chord out at the slice, one bit each, for `fires`.
    fired: std::cell::Cell<u8>,
}

type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool, u32);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns why the notes rule out those they rule out. A segment that opens
/// holds the bass held under it through octave restrikes (`held_bass_by_pitch_class`).
pub fn hear_all(pending: &mut Pending, moment: &Moment) -> ChordsHeard {
    let mut judged: HashMap<Heard, Result<ChordListening, RuledBy>> = HashMap::new();
    let mut ruled = Vec::with_capacity(pending.chord.hypotheses.len());
    for hypothesis in &mut pending.chord.hypotheses {
        let segment = &mut hypothesis.unit;
        let is_opening = segment.start as usize == moment.index;
        if is_opening && hypothesis.parent != ChordHypothesisId::NONE {
            let previous = &moment.layers.chord.get(hypothesis.parent).unit;
            segment.held_bass = held_bass_by_pitch_class(previous, segment.chord, moment);
        }
        let before = if is_opening { ChordListening::default() } else { segment.listening };
        let key =
            (segment.chord, segment.held_bass, segment.members_heard, before, is_opening, segment.start);
        let result = *judged.entry(key).or_insert_with(|| hear_segment(moment, segment, before));
        if let Ok(listening) = result {
            segment.listening = listening;
        }
        ruled.push(result.err());
    }
    super::chord_census::note_ruled(pending, &ruled);
    let line = line_heard(moment.slices, moment.index);
    ChordsHeard { ruled, line, fired: Default::default() }
}

pub(crate) fn hear_segment(
    moment: &Moment,
    segment: &ChordSegment,
    before: ChordListening,
) -> Result<ChordListening, RuledBy> {
    hear(&context_of(moment, segment), before)
}

/// Returns every reason for which the notes at the moment's slice rule the segment's chord out, for the trace.
pub(crate) fn all_ruling_segment(moment: &Moment, segment: &ChordSegment) -> Vec<RuledBy> {
    let is_opening = segment.start as usize == moment.index;
    let before = if is_opening { ChordListening::default() } else { segment.listening };
    all_ruling(&context_of(moment, segment), before)
}

fn context_of<'a>(moment: &Moment<'a>, segment: &ChordSegment) -> ChordSliceContext<'a> {
    let is_opening = segment.start as usize == moment.index;
    let context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    ChordSliceContext { members_heard: segment.members_heard, ..context.from(segment.start as usize) }
}

/// Why a new chord enters after the chord before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Enters {
    /// It opens the piece.
    FirstChord,
    /// The notes point away from the chord before (`points_to_new_chord`).
    PointsAway,
    /// The notes state a triad of the seventh chord before, which lacks its root (`states_rootless`).
    LacksRoot,
    /// The notes state no chord, and one struck lies outside the chord before.
    LineLeaves,
    /// A unit test switched off the test that kept the chord out.
    #[cfg(test)]
    SwitchedOff,
}

impl Passed for Enters {
    #[cfg(test)]
    const SWITCHED_OFF: Enters = Enters::SwitchedOff;
}

/// Why a new chord does not enter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEntry {
    /// No note sounding points away from the chord before.
    NothingPointsAway,
    /// The notes state no chord, and none struck lies outside the chord before.
    LineStays,
    /// The notes state no chord, and the new chord does not hold the whole line.
    LacksLine,
}

impl Reason for NoEntry {
    fn rule(&self) -> &'static str {
        match self {
            NoEntry::NothingPointsAway => "chord.points_away",
            NoEntry::LineStays => "chord.line_leaves",
            NoEntry::LacksLine => "chord.holds_line",
        }
    }
}

impl ChordsHeard {
    /// Decides whether a new chord, `chord`, may open after the hypothesis's segment before: where the notes
    /// point away from the chord held (`points_to_new_chord`). Where they state no chord, the harmony a line
    /// implies is unsettled among the chords that hold its notes (decision 13 of docs/design/listener-state.md):
    /// a new chord enters where a note struck lies outside the chord held, and only as one that holds every note
    /// of the line since its implied harmony came into play (`line_heard`), so that the options narrow as the line
    /// goes on and widen again only where it leaves no triad holding them all.
    pub fn enters(
        &self,
        moment: &Moment,
        hypothesis: &PendingKeyHypothesis,
        chord: Chord,
    ) -> Result<Enters, NoEntry> {
        let entered = leaves(moment, hypothesis.previous)
            .and_then(|why| self.holds_line(hypothesis.previous, chord).map(|()| why));
        if entered.is_err() && super::fires::is_on() {
            self.report_kept_out(moment, hypothesis.previous);
        }
        entered
    }

    /// Returns every reason that keeps the hypothesis's new chord from entering, in the order in which `enters` tests
    /// for them, for the trace.
    pub fn all_stopping(
        &self,
        moment: &Moment,
        hypothesis: &PendingKeyHypothesis,
        chord: Chord,
    ) -> impl Iterator<Item = NoEntry> + use<> {
        let line = self.holds_line(hypothesis.previous, chord);
        leaves(moment, hypothesis.previous).err().into_iter().chain(line.err())
    }

    /// Tests whether a new chord holds the whole line, where the notes state no chord.
    fn holds_line(&self, previous: KeyHypothesisId, chord: Chord) -> Result<(), NoEntry> {
        let lacks =
            previous != KeyHypothesisId::NONE && self.line.is_some_and(|line| !may_imply(chord, line));
        fails(lacks, || NoEntry::LacksLine)
    }

    /// Prints, once a slice for each kind, where a chord is kept from entering that the test of entry let in before
    /// its two conditions: any chord where the notes state no chord, and a new bass alone elsewhere.
    fn report_kept_out(&self, moment: &Moment, previous: KeyHypothesisId) {
        let (slices, index) = (moment.slices, moment.index);
        let before = moment.layers.segment(previous).heard.chord;
        let kind = match states_no_chord(slices, index) {
            true => 0,
            false if !points_to_new_chord(slices, index, before) && bass_moves(slices, index) => 1,
            false => return,
        };
        if self.fired.get() & 1 << kind == 0 {
            self.fired.set(self.fired.get() | 1 << kind);
            super::fires::print_entry(["entry_line", "entry_restated"][kind], slices[index].start);
        }
    }
}

/// Reports whether the lowest note is struck at the slice on another pitch class than the lowest before it.
fn bass_moves(slices: &[Slice], index: usize) -> bool {
    let lowest = |slice: &Slice| slice.notes.first().map(|note| note.midi.rem_euclid(12));
    let struck = slices[index].notes.first().is_some_and(|note| note.attacked);
    index > 0 && struck && lowest(&slices[index]) != lowest(&slices[index - 1])
}

/// What the test of a new chord's entry (`ChordsHeard::enters`) reads of the history the chord opens after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryRead {
    /// Nothing: the chord opens the piece.
    Free,
    /// Whether the notes point away from the chord held.
    PointsAway(bool),
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`. Which case let
/// a chord in keeps no two histories apart.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    match leaves(moment, previous) {
        Ok(Enters::FirstChord) => EntryRead::Free,
        why => EntryRead::PointsAway(why.is_ok()),
    }
}

/// Decides whether the notes leave the chord of the history whose last segment is `previous`, so that a new chord may
/// enter.
fn leaves(moment: &Moment, previous: KeyHypothesisId) -> Result<Enters, NoEntry> {
    if previous == KeyHypothesisId::NONE {
        return Ok(Enters::FirstChord);
    }
    let before = moment.layers.segment(previous).heard.chord;
    let (slices, index) = (moment.slices, moment.index);
    if states_no_chord(slices, index) {
        let leaves = strikes_outside(&slices[index], before).then_some(Enters::LineLeaves);
        return found(leaves, || NoEntry::LineStays);
    }
    if points_to_new_chord(slices, index, before) {
        return Ok(Enters::PointsAway);
    }
    let rootless = states_rootless(&slices[index], before);
    if rootless && super::fires::is_on() {
        super::fires::print_chord("rootless_entry", slices[index].start, before);
    }
    found(rootless.then_some(Enters::LacksRoot), || NoEntry::NothingPointsAway)
}

/// Reports whether a note struck at the slice lies outside the chord: where the notes state no chord, the note of
/// the line that a chord held lacks is what points away from it.
fn strikes_outside(slice: &Slice, chord: Chord) -> bool {
    slice.notes.iter().any(|note| note.attacked && chord.member_index_enharmonic(note.tpc).is_none())
}
