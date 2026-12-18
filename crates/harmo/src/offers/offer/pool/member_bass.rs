//! The bass heard under a nonchord tone in the bass, for the offering of pasts in the search that holds a listener
//! state: where the lowest note at the moment is no member of the chord a history's reading names, the bass
//! heard is the member of that chord last heard lowest since the chord began (docs/design/listener-state.md, "The
//! bass, and a pedal point"; decision 21).

use crate::engine::model::KeyHypothesisId;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::theory::label::Label;

/// Returns the member of the chord of a history's reading (`hypothesis`, reading `label`) last heard lowest since
/// that chord began, where the lowest note at the moment is no member of it; otherwise `None`.
pub fn of(heard: &Heard, hypothesis: KeyHypothesisId, label: Label) -> Option<Tpc> {
    let start = heard.segment_at(hypothesis, heard.now())?.heard.start as usize;
    since(heard, label, start)
}

/// Returns what `of` returns for a reading whose chord began at slice `start`.
pub fn since(heard: &Heard, label: Label, start: usize) -> Option<Tpc> {
    let (slices, now) = (heard.slices(), heard.now());
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    if member_of(slices[now].bass()?.tpc).is_some() {
        return None;
    }
    let mut basses = (start..=now).rev().filter_map(|i| slices[i].bass());
    basses.find_map(|note| member_of(note.tpc))
}

/// Returns the member of a reading's chord heard lowest in register among the notes that sound lowest from slice
/// `first` to slice `last`, the moment's beat: the real bass of an accompaniment figure over the chord. Kostka, Payne and Almén hear the other notes that the left hand plays in
/// such a figure as "inner voices that are simply filling in the chords. They are not part of the bass line, so we
/// would not consider these notes to be creating inversions at all" (2023, p. 115), and the real bass "will depend on
/// the context, taking into account such factors as metric placement, duration, and register" (p. 134); of these,
/// register is the one that a figure's lowest note keeps however it falls against the beat (decision 25). The trial
/// of decision 25's alternative (`Alternative::BassStruckFirst`) takes the bass heard first in the beat instead,
/// where it is a member: in a bass arpeggiation the note struck first on the beat "is the primary bass note in the
/// measure", and the notes after it serve "the dual purpose of providing the 3rd of the chord and of giving the bass
/// some variety" (p. 115).
pub fn lowest_in_span(heard: &Heard, label: Label, (first, last): (usize, usize)) -> Option<Tpc> {
    let chord = label.chord();
    let member_of = |tpc: Tpc| chord.members().find(|&m| pitch_class(m) == pitch_class(tpc));
    let mut basses = heard.slices()[first..=last].iter().filter_map(|slice| slice.bass());
    let real = match is_on(Alternative::BassStruckFirst) {
        true => basses.next()?,
        false => basses.filter(|note| member_of(note.tpc).is_some()).min_by_key(|note| note.midi)?,
    };
    member_of(real.tpc)
}
