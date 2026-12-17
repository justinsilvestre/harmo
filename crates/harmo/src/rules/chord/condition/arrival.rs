//! The bass of a dominant reaching its tonic (docs/design/listener-state.md, "The bass, and a pedal point"): at
//! an authentic cadence "the I chord begins as soon as the tonic note is reached in the bass", and "it would be
//! incorrect to analyze the first beat of the second measure as a vii° or V7 over a pedal point A♭" (Kostka, Payne
//! and Almén 2023, p. 198); where "the notes of the V or V7 chord sometimes recur over the tonic pitch in the bass
//! ... it is better to analyze the upper notes as suspensions and retardations, rather than analyzing the bass
//! note as a pedal point or as an anticipation" (p. 211). So where the bass leaves the root of a major triad or
//! dominant seventh chord for the note a fourth above or a fifth below, that note is neither pedal nor anticipation
//! of the chord, and the chord is ruled out there. Reached by leap, the note could otherwise only be an appoggiatura
//! (pp. 205-206), so a bass that moves on by step, as in a figure G2-C3-D3 over G, leaves the chord in play. The
//! root must be the lowest note just before the bass is struck, and other notes must sound with the bass: a single
//! line, alone or in octaves, that leaps from a chord's root to the fourth above it, as a melody does over a rest of
//! its accompaniment, has no notes over a bass. The rule reads the chord, not the key: a major triad or dominant
//! seventh is the dominant of the key a fifth below whatever key names it.

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::theory::chord::Quality;

/// Reports whether the bass struck at the context's slice, under other notes, leaves the root of the context's
/// chord, a major triad or dominant seventh chord, sounded as the bass, for the note a fifth below it, and does not
/// move on by step within the look-ahead. With `wide` (`Alternative::TonicBassEntry`), the chord may also begin at
/// the slice, and a leading-tone chord of the same tonic (a diminished triad, diminished or half-diminished seventh
/// chord on the note a semitone below it) is ruled out alike, as KPA p. 198 names "a vii° or V7" together.
pub fn reaches_tonic(context: &ChordSliceContext, wide: bool) -> bool {
    let (slice, chord) = (context.slice, context.chord);
    let Some(tonic) = tonic_of(chord.root, chord.quality, wide) else { return false };
    let Some(bass) = slice.bass().filter(|bass| bass.attacked) else { return false };
    let is_tonic = pitch_class(bass.tpc) == pitch_class(tonic);
    if (context.is_opening && !wide) || !is_tonic || slice.is_single_line() {
        return false;
    }
    let before = context.index.checked_sub(1).and_then(|before| context.slices[before].bass());
    let from_dominant = before.is_some_and(|before| pitch_class(before.tpc) == pitch_class(tonic + 1));
    let line = NoteLine::heard_by_listener(context.slices, context.index, bass, slice.start + LOOK_AHEAD);
    from_dominant && !matches!(line.departure(), Motion::Step(_))
}

/// Returns the tonic a chord is the dominant of, on the line of fifths: a fifth below the root of a major triad or
/// dominant seventh chord, and with `wide`, a semitone above the root of a leading-tone chord.
fn tonic_of(root: Tpc, quality: Quality, wide: bool) -> Option<Tpc> {
    match quality {
        Quality::Major | Quality::DominantSeventh => Some(root - 1),
        Quality::Diminished | Quality::DiminishedSeventh | Quality::HalfDiminishedSeventh if wide => {
            Some(root - 5)
        }
        _ => None,
    }
}
