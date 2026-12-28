//! The bass heard under a nonchord tone in the bass, for the offering of pasts in the search that holds a listener
//! state: where the lowest note at the moment is no member of the chord a history's reading names, the bass
//! heard is the member of that chord last heard lowest since the chord began (docs/design/listener-state.md, "The
//! bass, and a pedal point"; decision 21).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::evidence::notes::chord_span;
use crate::offers::offer::pool::tonic_pedal;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::grounds::HeardNote;
use crate::theory::label::Label;

/// A member of a chord heard as its bass, with the note that sounds it; for the root of a chord above a tonic pedal, the
/// pedal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemberBass {
    pub member: Tpc,
    pub note: HeardNote,
    /// The lowest note at the moment, where it is no member of the chord and so not heard as its bass.
    pub over: Option<HeardNote>,
}

/// Returns the member of the chord of a history's reading (`hypothesis`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; otherwise `None`.
pub fn of(heard: &Heard, hypothesis: KeyHypothesisId, label: Label) -> Option<MemberBass> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    since(heard, label, chord_span(heard, (hypothesis, None), &segment))
}

/// Returns what `of` returns for a reading whose chord lasts from slice `start` to slice `end`; for a chord above a tonic
/// pedal, no member of which has sounded lowest, its root, since no inversion is written there (`tonic_pedal`; decision 54).
pub fn since(heard: &Heard, label: Label, (start, end): (usize, usize)) -> Option<MemberBass> {
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let lowest = HeardNote::lowest(slices, now)?;
    if member_of(lowest.tpc()).is_some() {
        return None;
    }
    let mut basses = (start..=now).rev().filter_map(|i| HeardNote::lowest(slices, i));
    let over_pedal = || {
        let pedal = tonic_pedal::under(slices, (start, now, end), &label)?;
        Some(MemberBass { member: chord.root, note: pedal.bass, over: None })
    };
    let bass =
        |note: HeardNote| Some(MemberBass { member: member_of(note.tpc())?, note, over: Some(lowest) });
    basses.find_map(bass).or_else(over_pedal)
}

/// Returns the member of a reading's chord heard lowest in register among the notes that sound lowest from slice
/// `first` to slice `last`, the moment's beat: the real bass of an accompaniment figure over the chord. Kostka, Payne and Almén hear the other notes that the left hand plays in
/// such a figure as "inner voices that are simply filling in the chords. They are not part of the bass line, so we
/// would not consider these notes to be creating inversions at all" (2023, p. 115), and the real bass "will depend on
/// the context, taking into account such factors as metric placement, duration, and register" (p. 134); of these,
/// register is the one that a figure's lowest note keeps however it falls against the beat (decision 25).
pub fn lowest_in_span(heard: &Heard, label: Label, (first, last): (usize, usize)) -> Option<MemberBass> {
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let basses = (first..=last).filter_map(|at| HeardNote::lowest(heard.slices(), at));
    let over = HeardNote::lowest(heard.slices(), heard.now()).filter(|note| member_of(note.tpc()).is_none());
    let bass = |note: HeardNote| Some(MemberBass { member: member_of(note.tpc())?, note, over });
    let members = basses.filter_map(bass);
    members.min_by_key(|bass| bass.note.note(heard.slices()).midi)
}
