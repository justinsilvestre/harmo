//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::{Ruled, hear};
use crate::rules::chord::contradiction::points_to_new_chord;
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
    /// Reports whether a new chord may open after the hypothesis's segment before: where the notes point away
    /// from the chord held (`points_to_new_chord`), and wherever they state no chord. There the harmony a line
    /// implies is unsettled among the chords it fits (decision 13 of docs/design/listener-state.md), so each
    /// may enter and is held until a note contradicts it.
    pub fn enters(&self, moment: &Moment, hypothesis: &PendingKeyHypothesis) -> bool {
        match entry_read(moment, hypothesis.previous) {
            EntryRead::Free => true,
            EntryRead::PointsAway(points) => points,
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
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    if previous == KeyHypothesisId::NONE {
        return EntryRead::Free;
    }
    let before = moment.layers.segment(previous).heard.chord;
    EntryRead::PointsAway(points_to_new_chord(moment.slices, moment.index, before))
}
