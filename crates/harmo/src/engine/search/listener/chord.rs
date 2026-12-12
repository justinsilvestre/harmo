//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::{Ruled, hear};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::score::slicing::Slice;
use crate::score::thin_texture::MOST_SOUNDING_TOGETHER;
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// What the chord conditions found at a slice.
pub struct ChordsHeard {
    /// For each chord hypothesis proposed, why the notes rule it out, if they do.
    pub ruled: Vec<Option<Ruled>>,
}

type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns why the notes rule out those they rule out. A segment that opens
/// holds the bass held under it through octave restrikes (`held_bass_by_pitch_class`).
pub fn hear_all(pending: &mut Pending, moment: &Moment) -> ChordsHeard {
    let mut judged: HashMap<Heard, Result<ChordListening, Ruled>> = HashMap::new();
    let mut ruled = Vec::with_capacity(pending.chord.hypotheses.len());
    for hypothesis in &mut pending.chord.hypotheses {
        let segment = &mut hypothesis.unit;
        let is_opening = segment.start as usize == moment.index;
        if is_opening && hypothesis.parent != ChordHypothesisId::NONE {
            let previous = &moment.layers.chord.get(hypothesis.parent).unit;
            segment.held_bass = held_bass_by_pitch_class(previous, segment.chord, moment);
        }
        let before = if is_opening { ChordListening::default() } else { segment.listening };
        let key = (segment.chord, segment.held_bass, segment.members_heard, before, is_opening);
        let result = *judged.entry(key).or_insert_with(|| hear_segment(moment, segment, before));
        if let Ok(listening) = result {
            segment.listening = listening;
        }
        ruled.push(result.err());
    }
    super::chord_census::note_ruled(pending, &ruled);
    ChordsHeard { ruled }
}

fn hear_segment(
    moment: &Moment,
    segment: &ChordSegment,
    before: ChordListening,
) -> Result<ChordListening, Ruled> {
    let is_opening = segment.start as usize == moment.index;
    let mut context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    context.members_heard = segment.members_heard;
    hear(&context, before)
}

impl ChordsHeard {
    /// Reports whether a new chord, `chord`, may open after the hypothesis's segment before: where the notes
    /// point away from the chord held (`points_to_new_chord`), or, in a line, where a note outside it is
    /// struck (`strikes_outside`). There the harmony a line implies is unsettled among the chords it fits
    /// (decision 13 of docs/design/listener-state.md), so each may enter and is held until a note contradicts it.
    pub fn enters(&self, moment: &Moment, hypothesis: &PendingKeyHypothesis, chord: Chord) -> bool {
        match entry_read(moment, hypothesis.previous) {
            EntryRead::Free => true,
            EntryRead::PointsAway(points) => points,
            EntryRead::Implied(before) => fits_better(moment.slices, moment.index, chord, before),
        }
    }
}

/// What the test of a new chord's entry (`ChordsHeard::enters`) reads of the history the chord opens after.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryRead {
    /// Nothing: the chord opens the piece.
    Free,
    /// Whether the notes point away from the chord held.
    PointsAway(bool),
    /// The chord held, where the notes state no chord and the trial of decision 13's alternative is on: a new
    /// chord enters only where the notes fit it better than the chord held, as `chord.implied_harmony` decided.
    Implied(Chord),
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    if previous == KeyHypothesisId::NONE {
        return EntryRead::Free;
    }
    let before = moment.layers.segment(previous).heard.chord;
    if is_on(Alternative::ImpliedBefore) && states_no_chord(moment.slices, moment.index) {
        return EntryRead::Implied(before);
    }
    let (slices, index) = (moment.slices, moment.index);
    let points = match is_line(slices, index) {
        true => strikes_outside(&slices[index], before),
        false => points_to_new_chord(slices, index, before),
    };
    EntryRead::PointsAway(points)
}

/// Reports whether the notes at the slice are a line: they state no chord, or sound one pitch class, alone or
/// doubled in octaves.
fn is_line(slices: &[Slice], index: usize) -> bool {
    let classes = slices[index].notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
    classes.count_ones() <= 1 || states_no_chord(slices, index)
}

/// Reports whether a note outside `before` is struck at the slice. In a line, each note is its lowest, so a new
/// lowest note points to no new chord: the notes of an arpeggio are heard "as if ... played at the same time"
/// (Burstein and Straus 2016, p. 125), and notes outside a chord are classed against the chord already heard
/// (Kostka, Payne and Almén 2023, p. 185). A new chord enters there where a note outside the chord held sounds,
/// which may contradict it (decision 13 of docs/design/listener-state.md).
fn strikes_outside(slice: &Slice, before: Chord) -> bool {
    slice.notes.iter().any(|note| note.attacked && before.member_index_enharmonic(note.tpc).is_none())
}

/// How far ahead the notes are read for the harmony a line implies, in quarter notes, as `chord.implied_harmony`
/// reads them.
const IMPLIED_SPAN: f64 = 2.0;

/// Reports whether the notes from the slice over the next two quarter notes, while no more than two pitch
/// classes sound together, fit `chord` better than `before`: the share of their sounding time that the chord's
/// members take.
fn fits_better(slices: &[Slice], index: usize, chord: Chord, before: Chord) -> bool {
    let end = slices[index].start + IMPLIED_SPAN;
    let classes =
        |slice: &Slice| slice.notes.iter().fold(0u16, |set, note| set | 1 << note.midi.rem_euclid(12));
    let is_thin = |slice: &Slice| classes(slice).count_ones() <= MOST_SOUNDING_TOGETHER;
    let line = slices[index..].iter().take_while(|slice| slice.start < end && is_thin(slice));
    let (mut fit, mut fit_before) = (0.0, 0.0);
    for slice in line {
        let time = (slice.start + slice.duration).min(end) - slice.start;
        let share = |chord: Chord| {
            let members = slice.notes.iter().filter(|note| chord.member_index_enharmonic(note.tpc).is_some());
            members.count() as f64 / slice.notes.len().max(1) as f64
        };
        fit += time * share(chord);
        fit_before += time * share(before);
    }
    fit > fit_before + 1e-9
}
