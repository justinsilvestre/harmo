//! The bass heard under a nonchord tone in the bass, for the offering of pasts in the search that holds a listener
//! state: where the lowest note at the moment is no member of the chord a history's reading names, the bass
//! heard is the member of that chord last heard lowest since the chord began (docs/design/listener-state.md, "The
//! bass, and a pedal point"; decision 21).

use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::offers::evidence::notes::chord_span;
use crate::offers::offer::pool::tonic_pedal;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::label::Label;

/// Returns the member of the chord of a history's reading (`hypothesis`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; otherwise `None`.
pub fn of(heard: &Heard, hypothesis: KeyHypothesisId, label: Label) -> Option<Tpc> {
    let segment = heard.segment_at(hypothesis, heard.now())?;
    since(heard, label, chord_span(heard, (hypothesis, None), &segment))
}

/// Returns what `of` returns for a reading whose chord lasts from slice `start` to slice `end`; for a chord above a tonic
/// pedal, no member of which has sounded lowest, its root, since no inversion is written there (`tonic_pedal`; decision 54).
pub fn since(heard: &Heard, label: Label, (start, end): (usize, usize)) -> Option<Tpc> {
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    if member_of(slices[now].bass()?.tpc).is_some() {
        return None;
    }
    let mut basses = (start..=now).rev().filter_map(|i| slices[i].bass());
    let is_over_pedal = || tonic_pedal::is_under(slices, (start, now, end), &label);
    basses.find_map(|note| member_of(note.tpc)).or_else(|| is_over_pedal().then_some(chord.root))
}

/// Returns the member of a reading's chord heard lowest in register among the notes that sound lowest from slice
/// `first` to slice `last`, the moment's beat: the real bass of an accompaniment figure over the chord. Kostka, Payne and Almén hear the other notes that the left hand plays in
/// such a figure as "inner voices that are simply filling in the chords. They are not part of the bass line, so we
/// would not consider these notes to be creating inversions at all" (2023, p. 115), and the real bass "will depend on
/// the context, taking into account such factors as metric placement, duration, and register" (p. 134); of these,
/// register is the one that a figure's lowest note keeps however it falls against the beat (decision 25).
pub fn lowest_in_span(heard: &Heard, label: Label, (first, last): (usize, usize)) -> Option<Tpc> {
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let basses = heard.slices()[first..=last].iter().filter_map(|slice| slice.bass());
    let lowest = basses.filter(|note| member_of(note.tpc).is_some()).min_by_key(|note| note.midi)?;
    member_of(lowest.tpc)
}
