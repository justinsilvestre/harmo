//! Hears the chord hypotheses proposed at a slice by the listener state's chord conditions
//! (`rules::chord::condition`), keeping in each chord segment what the conditions read at the next slice.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChordListening;
use crate::engine::model::{ChordHypothesisId, ChordSegment, HeldBass, KeyHypothesisId};
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::rules::chord::condition::{Ruled, hear};
use crate::rules::chord::contradiction::{points_to_new_chord, states_no_chord};
use crate::theory::chord::Chord;
use std::collections::HashMap;

/// What the chord conditions found at a slice.
pub struct ChordsHeard {
    /// For each chord hypothesis proposed, why the notes rule it out, if they do.
    pub ruled: Vec<Option<Ruled>>,
    /// For each chord hypothesis held before the slice, whether the notes rule out every extension of it.
    extensions_ruled: HashMap<ChordHypothesisId, bool>,
}

type Heard = (Chord, Option<HeldBass>, u8, ChordListening, bool);

/// Hears every chord hypothesis proposed at the moment's slice, storing in each segment what the listener
/// holds of it after the slice, and returns why the notes rule out those they rule out.
pub fn hear_all(pending: &mut Pending, moment: &Moment) -> ChordsHeard {
    let mut judged: HashMap<Heard, Result<ChordListening, Ruled>> = HashMap::new();
    let mut ruled = Vec::with_capacity(pending.chord.hypotheses.len());
    let mut extensions_ruled: HashMap<ChordHypothesisId, bool> = HashMap::new();
    for hypothesis in &mut pending.chord.hypotheses {
        let segment = &mut hypothesis.unit;
        let is_opening = segment.start as usize == moment.index;
        let before = if is_opening { ChordListening::default() } else { segment.listening };
        let key = (segment.chord, segment.held_bass, segment.members_heard, before, is_opening);
        let result = *judged.entry(key).or_insert_with(|| hear_segment(moment, segment, before));
        if let Ok(listening) = result {
            segment.listening = listening;
        }
        if !is_opening {
            *extensions_ruled.entry(hypothesis.parent).or_insert(true) &= result.is_err();
        }
        ruled.push(result.err());
    }
    ChordsHeard { ruled, extensions_ruled }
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
    /// Reports whether a new chord may open after the hypothesis's segment before: where the notes state a
    /// chord, where they point away from the chord held (`points_to_new_chord`); where they state none, only
    /// where they rule the chord held out, since the harmony a line implies stays unsettled until a note
    /// contradicts it (decision 13 of docs/design/listener-state.md).
    pub fn enters(&self, moment: &Moment, hypothesis: &PendingKeyHypothesis) -> bool {
        match entry_read(moment, hypothesis.previous) {
            EntryRead::Free => true,
            EntryRead::PointsAway(points) => points,
            EntryRead::ExtensionsOf(held) => self.extensions_ruled.get(&held).copied().unwrap_or(true),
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
    /// Where the notes state no chord, the chord hypothesis held, whose extensions the notes may all rule out.
    ExtensionsOf(ChordHypothesisId),
}

/// Returns what the test of a new chord's entry reads of the history whose last segment is `previous`.
pub fn entry_read(moment: &Moment, previous: KeyHypothesisId) -> EntryRead {
    if previous == KeyHypothesisId::NONE {
        return EntryRead::Free;
    }
    let layers = moment.layers;
    if states_no_chord(moment.slices, moment.index) {
        return EntryRead::ExtensionsOf(layers.key.get(previous).reads);
    }
    let before = layers.segment(previous).heard.chord;
    EntryRead::PointsAway(points_to_new_chord(moment.slices, moment.index, before))
}
