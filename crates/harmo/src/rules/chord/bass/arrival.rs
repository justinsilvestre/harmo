//! Judges whether an upper note outside a chord sounds over a bass that has just arrived as a member of that
//! chord, and resolves by step into it: a suspension or appoggiatura of the chord the bass arrives with.
//! The judgement looks no further ahead than the resolution of an ornamental figure may.

use crate::pitch::pitch_class;
use crate::rules::chord::ornament_figure::{LOOK_AHEAD, resolution};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Chord;

/// Returns whether `note`, an upper note of slice `index` outside `chord`, has sounded without a break since
/// a beat at metric level `level` or stronger, less than the look-ahead before, where the bass was struck on
/// a new pitch class that belongs to `chord`, and whether the note then moves by step to a member of `chord`.
pub fn is_arrival_figure(slices: &[Slice], index: usize, note: &SliceNote, chord: Chord, level: u8) -> bool {
    let is_member = |tpc| chord.member_index_enharmonic(tpc).is_some();
    let Some(arrival) = strong_onset_under(slices, index, note, level) else { return false };
    let is_recent = slices[index].start - slices[arrival].start < LOOK_AHEAD;
    let resolves = resolution(slices, index, note).is_some_and(|(_, to)| is_member(to.tpc));
    !is_member(note.tpc) && is_recent && resolves && is_arriving_bass(slices, arrival, note, is_member)
}

/// Returns the latest slice at or before `index`, at metric level `level` or stronger,
/// from which the note has sounded without a break until slice `index`.
fn strong_onset_under(slices: &[Slice], index: usize, note: &SliceNote, level: u8) -> Option<usize> {
    let mut at = index;
    loop {
        let here = slices[at].notes.iter().find(|n| n.midi == note.midi)?;
        if slices[at].metric_level >= level {
            return Some(at);
        }
        if here.attacked || at == 0 {
            return None;
        }
        at -= 1;
    }
}

/// Returns whether the bass of slice `index` lies below the note, is struck on another pitch class than
/// the bass of the slice before, and passes `is_member`.
fn is_arriving_bass(
    slices: &[Slice],
    index: usize,
    note: &SliceNote,
    is_member: impl Fn(i32) -> bool,
) -> bool {
    let Some(bass) = slices[index].bass() else { return false };
    let before = index.checked_sub(1).and_then(|i| slices[i].bass());
    let is_new = before.is_some_and(|b| pitch_class(b.tpc) != pitch_class(bass.tpc));
    bass.midi < note.midi && bass.attacked && is_new && is_member(bass.tpc)
}
