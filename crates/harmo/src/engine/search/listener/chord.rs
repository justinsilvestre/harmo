//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass};
use crate::engine::moment::Moment;
use crate::engine::search::pending::Pending;
use crate::engine::search::segment_extension::held_bass_by_pitch_class;
use crate::rules::chord::condition::{RuledBy, hear};
use crate::theory::chord::Chord;
use std::collections::HashMap;

type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool, u32);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns for each why the notes rule it out, if they do. A segment that opens
/// holds the bass held under it through octave restrikes (`held_bass_by_pitch_class`).
pub fn hear_all(pending: &mut Pending, moment: &Moment) -> Vec<Option<RuledBy>> {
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
    ruled
}

pub(crate) fn hear_segment(
    moment: &Moment,
    segment: &ChordSegment,
    before: ChordListening,
) -> Result<ChordListening, RuledBy> {
    hear(&context_of(moment, segment), before)
}

/// Returns every reason for which the notes at the moment's slice rule the segment's chord out.
#[cfg(test)]
pub(crate) fn all_ruling_segment(moment: &Moment, segment: &ChordSegment) -> Vec<RuledBy> {
    let is_opening = segment.start as usize == moment.index;
    let before = if is_opening { ChordListening::default() } else { segment.listening };
    crate::rules::chord::condition::all_ruling(&context_of(moment, segment), before)
}

/// Returns the context in which the chord conditions judge a segment at the moment's slice.
pub fn context_of<'a>(moment: &Moment<'a>, segment: &ChordSegment) -> ChordSliceContext<'a> {
    let is_opening = segment.start as usize == moment.index;
    let context =
        ChordSliceContext::at(moment.slices, moment.index, segment.chord, is_opening).over(segment.held_bass);
    ChordSliceContext { members_heard: segment.members_heard, ..context.from(segment.start as usize) }
}
