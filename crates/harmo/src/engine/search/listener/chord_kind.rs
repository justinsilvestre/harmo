//! Why a listener state holds its chord at a slice, as the count of held chords (`chord_census`) and the offering
//! of unsettled readings (`offers::offered::by_states::unsettled`) read it.

use crate::engine::model::{ChordSegment, KeyHypothesisId};
use crate::heard::Heard;
use crate::pitch::pitch_class;
use crate::rules::chord::contradiction::states_no_chord;
use crate::score::slicing::Slice;

/// Why a held state's chord is held at a slice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChordKind {
    /// Another chord stated by the notes is in play over a passing, neighbor or held bass (decision 9).
    Kept,
    /// The notes around the slice state no chord, so the chord is one the line may imply (decision 13).
    Implied,
    /// Every note sounding is a member: the notes state the chord now.
    Stated,
    /// The chord opens at the slice with notes outside it sounding, taken as nonchord tones.
    Entered,
    /// The chord began earlier and notes outside it sound now: nothing has contradicted it since.
    Carried,
}

/// Returns why the segment's chord is held at slice `index`.
pub fn kind_of(segment: &ChordSegment, slices: &[Slice], index: usize) -> ChordKind {
    if segment.listening.change.is_some() {
        return ChordKind::Kept;
    }
    if states_no_chord(slices, index) {
        return ChordKind::Implied;
    }
    let is_member = |tpc| segment.chord.member_index_enharmonic(tpc).is_some();
    match (slices[index].notes.iter().all(|note| is_member(note.tpc)), segment.start as usize == index) {
        (true, _) => ChordKind::Stated,
        (false, true) => ChordKind::Entered,
        (false, false) => ChordKind::Carried,
    }
}

/// The pitch classes of the members heard and the bass: chords held with the same are options of one
/// unsettled reading.
pub fn options_key(segment: &ChordSegment) -> (u16, u8) {
    let heard = segment
        .chord
        .members()
        .enumerate()
        .filter(|&(i, _)| segment.has_heard_member(i))
        .fold(0u16, |set, (_, tpc)| set | 1 << pitch_class(tpc));
    (heard, pitch_class(segment.bass_tpc()))
}

/// Returns the kind of the chord that a hypothesis heard holds at the moment heard, with what makes its options
/// one reading (`options_key`), from the hypothesis it grew from at that moment.
pub fn kind_heard(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<(ChordKind, (u16, u8))> {
    let (now, limit) = (heard.now(), heard.first_stored_after(heard.now()));
    let mut id = hypothesis;
    while id.0 >= limit {
        id = heard.parent_of(id);
        if id == KeyHypothesisId::NONE {
            return None;
        }
    }
    let segment = heard.segment(id).heard;
    Some((kind_of(&segment, heard.slices(), now), options_key(&segment)))
}
