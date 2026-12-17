//! The test of a new chord's entry read from the notes heard in the texture (docs/design/listener-state.md,
//! decision 37): the notes sounding with the implied voices heard by the report point. A chord enters on the notes
//! heard together, so that a note an arpeggio leapt from and comes back to still points away from the chord held
//! while the line plays the other notes of its chord.

use crate::heard::lagged_slice;
use crate::rules::chord::contradiction::BRIEF;
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::slicing::Slice;
use crate::score::texture::{TextureAnalysis, Why};
use crate::score::thin_texture::{MOST_SOUNDING_TOGETHER, states_chord};
use crate::theory::chord::Chord;

/// What points away from the chord held at a slice, read from the notes heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointsAway {
    No,
    /// A note struck points away, as `contradiction::points_to_new_chord` reads it, or a new bass under a note
    /// heard outside the chord.
    Yes,
    /// Only implied voices heard at the slice, where a note is struck, lie outside the chord held: their pitch
    /// classes, which the chord that enters must hold.
    ByVoices(u16),
}

/// Returns whether the notes heard within a quarter note of the slice state no chord, as `states_no_chord` reads
/// the notes sounding: no slice there has more than two pitch classes heard, and together they hold no complete
/// chord. The notes heard include the implied voices (decision 13), read at the report point of slice `index`.
pub fn states_no_chord_in_texture(slices: &[Slice], index: usize, analysis: &TextureAnalysis) -> bool {
    let report = lagged_slice(slices, index, LOOK_AHEAD);
    let at = slices[index].start;
    let is_near =
        |i: &usize| slices[*i].start < at + 1.0 && slices[*i].start + slices[*i].duration > at - 1.0;
    let before = (0..index).rev().take_while(is_near);
    let near = before.chain((index..=report).take_while(is_near));
    let (mut union, mut is_sparse) = (0u16, true);
    for i in near {
        let classes = analysis.classes_at(slices, i, report);
        union |= classes;
        is_sparse &= classes.count_ones() <= MOST_SOUNDING_TOGETHER;
    }
    union != 0 && is_sparse && !states_chord(union)
}

/// Returns what points away from the chord `before` at slice `index`, read from the notes heard by its report point:
/// a note outside the chord struck there or within a quarter note after it, or the lowest note struck there on
/// another pitch class than the lowest before it while a note heard lies outside the chord; failing these, implied
/// voices heard outside the chord at a slice where a note is struck.
pub fn points_away_in_texture(
    slices: &[Slice],
    index: usize,
    before: Chord,
    analysis: &TextureAnalysis,
) -> PointsAway {
    if index == 0 {
        return PointsAway::Yes;
    }
    let report = lagged_slice(slices, index, LOOK_AHEAD);
    let slice = &slices[index];
    let is_outside = |tpc| before.member_index_enharmonic(tpc).is_none();
    let heard = analysis.notes_at(slices, index, report);
    let lowest = |slice: &Slice| slice.notes.first().map(|note| note.midi.rem_euclid(12));
    let bass_struck = slice.notes.first().is_some_and(|note| note.attacked);
    let heard_outside = heard.iter().any(|heard| is_outside(heard.note.tpc));
    if bass_struck && lowest(slice) != lowest(&slices[index - 1]) && heard_outside {
        return PointsAway::Yes;
    }
    let until = slice.start + BRIEF;
    let soon = slices[index..].iter().take_while(|later| later.start < until);
    let mut struck = soon.flat_map(|later| later.notes.iter().filter(|note| note.attacked));
    if struck.any(|note| is_outside(note.tpc)) {
        return PointsAway::Yes;
    }
    let is_voice = |why: Why| matches!(why, Why::ImpliedVoice { .. });
    let voices = heard.iter().filter(|heard| is_voice(heard.why) && is_outside(heard.note.tpc));
    let classes = voices.fold(0u16, |set, heard| set | 1 << heard.note.midi.rem_euclid(12));
    let is_struck = slice.notes.iter().any(|note| note.attacked);
    match classes != 0 && is_struck {
        true => PointsAway::ByVoices(classes),
        false => PointsAway::No,
    }
}
