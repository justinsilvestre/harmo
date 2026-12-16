//! A dominant held as the bass reaches its tonic (docs/design/listener-state.md, "Where the chord changes"): "the
//! I chord begins as soon as the tonic note is reached in the bass. It would be incorrect to analyze the first beat
//! of the second measure as a vii° or V7 over a pedal point", since "a pedal point starts out as a chord tone and
//! only later becomes dissonant against the chords above it" (Kostka, Payne and Almén 2023, p. 198). The upper
//! notes that go on over the tonic are suspensions or retardations above it (pp. 198, 211), not the dominant held
//! over a nonchord tone in the bass.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::pitch::Tpc;
use crate::rules::chord::contradiction::states_no_chord;
use crate::theory::chord::{Chord, Quality};

/// Reports whether the context's chord is a dominant whose tonic the bass reaches at its slice from the dominant's
/// root, as at an authentic cadence: the lowest note is struck there, is the tonic the chord leads to and no member
/// of it, and the lowest note of the slice before is the chord's root. A bass that comes to the tonic by step, as a
/// passing tone under the dominant may, is not judged here; nor is a bare line, whose lowest note is its melody
/// and no bass under other voices (Kostka, Payne and Almén 2023, p. 134: in a melodic bass "inversions should not be
/// indicated").
pub fn reaches_tonic(context: &ChordSliceContext) -> bool {
    if is_on(Alternative::DominantOverTonic) || states_no_chord(context.slices, context.index) {
        return false;
    }
    let Some(bass) = context.slice.bass().filter(|bass| bass.attacked) else { return false };
    let is_goal = goal_of(context.chord).is_some_and(|goal| goal == bass.tpc);
    let before = context.index.checked_sub(1).and_then(|i| context.slices[i].bass());
    let root = crate::pitch::pitch_class(context.chord.root);
    let reached = before.is_some_and(|before| before.midi.rem_euclid(12) == i32::from(root));
    let fires = is_goal && reached && context.chord.member_index_enharmonic(bass.tpc).is_none();
    if fires && fires::is_on() {
        fires::print("tonic_reached", context.slice.start, context.slice.start, None);
    }
    fires
}

/// The tonic a dominant or leading-tone chord leads to.
fn goal_of(chord: Chord) -> Option<Tpc> {
    match chord.quality {
        Quality::Major | Quality::DominantSeventh => Some(chord.root - 1),
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh => {
            Some(chord.root - 5)
        }
        _ => None,
    }
}
