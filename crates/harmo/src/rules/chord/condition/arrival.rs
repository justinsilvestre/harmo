//! The bass of a dominant reaching its tonic (docs/design/listener-state.md, "The bass, and a pedal point"): at
//! an authentic cadence "the I chord begins as soon as the tonic note is reached in the bass", and "it would be
//! incorrect to analyze the first beat of the second measure as a vii° or V7 over a pedal point A♭" (Kostka, Payne
//! and Almén 2023, p. 198); where "the notes of the V or V7 chord sometimes recur over the tonic pitch in the bass
//! ... it is better to analyze the upper notes as suspensions and retardations, rather than analyzing the bass
//! note as a pedal point or as an anticipation" (p. 211). So a bass struck a fourth above, or a fifth below, the
//! root of a major triad or dominant seventh chord held in root position is no nonchord tone of that chord, and the
//! chord is ruled out there. The root must be the lowest note just before the bass is struck, and other notes must
//! sound with the bass: a single line, alone or in octaves, that leaps from a chord's root to the fourth above it,
//! as a melody does over a rest of its accompaniment, has no notes over a bass. The rule reads the chord, not the
//! key: a major triad or dominant seventh is the dominant of the key a fifth below whatever key names it.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::pitch_class;
use crate::theory::chord::Quality;

/// Reports whether the bass struck at the context's slice, under other notes, leaves the root of the context's
/// chord, a major triad or dominant seventh chord, sounded as the bass, for the note a fifth below it.
pub fn reaches_tonic(context: &ChordSliceContext) -> bool {
    let (slice, chord) = (context.slice, context.chord);
    let is_dominant = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let Some(bass) = slice.bass().filter(|bass| bass.attacked) else { return false };
    let is_tonic = pitch_class(bass.tpc) == pitch_class(chord.root - 1);
    if context.is_opening || !is_dominant || !is_tonic || slice.is_single_line() {
        return false;
    }
    let before = context.index.checked_sub(1).and_then(|before| context.slices[before].bass());
    before.is_some_and(|before| pitch_class(before.tpc) == pitch_class(chord.root))
}
