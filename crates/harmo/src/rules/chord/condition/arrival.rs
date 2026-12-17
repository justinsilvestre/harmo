//! The bass of a dominant reaching its tonic (docs/design/listener-state.md, "The bass, and a pedal point"): at
//! an authentic cadence "the I chord begins as soon as the tonic note is reached in the bass", and "it would be
//! incorrect to analyze the first beat of the second measure as a vii° or V7 over a pedal point A♭" (Kostka, Payne
//! and Almén 2023, p. 198); where "the notes of the V or V7 chord sometimes recur over the tonic pitch in the bass
//! ... it is better to analyze the upper notes as suspensions and retardations, rather than analyzing the bass
//! note as a pedal point or as an anticipation" (p. 211). So a bass struck a fourth above, or a fifth below, the
//! root of a major triad or dominant seventh chord held in root position is no nonchord tone of that chord, and
//! the chord is ruled out there. The rule reads the chord, not the key: a major triad or dominant seventh is the
//! dominant of the key a fifth below whatever key names it.

use super::change::previous_bass;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;

/// Reports whether the bass struck at the context's slice leaves the root of the context's chord, a major triad
/// or dominant seventh chord, for the note a fifth below it.
pub fn reaches_tonic(context: &ChordSliceContext) -> bool {
    let chord = context.chord;
    let is_dominant = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let Some(bass) = context.slice.bass().filter(|bass| bass.attacked) else { return false };
    if context.is_opening || !is_dominant || pitch_class(bass.tpc) != pitch_class(chord.root - 1) {
        return false;
    }
    let previous = previous_bass(context.slices, context.index, bass);
    previous.is_some_and(|previous| pitch_class(previous.tpc) == pitch_class(chord.root))
}
