//! Where the chord changes (decision 9 of docs/design/listener-state.md): once the notes state another chord,
//! the reading that hears the chord before going on is ruled out, unless the other chord is a passing or
//! neighbor chord, "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330),
//! or lies over a pedal point (Kostka, Payne and Almén 2023, p. 210). A bass that comes to the other chord by
//! leap is neither. Where it came by step, or is held, a change is in play until the return of the chord
//! before settles the other as embellishing it (KPA pp. 137, 140); a bass that moves on while the notes still
//! state another chord shows that chord lies not between two statements of the chord before.

use super::Ruled;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::lines::{Adjacent, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The triads, by quality.
const TRIADS: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented];

/// Returns the change in play after the context's slice, given the one in play before it, or why the notes
/// rule the chord out.
pub fn follow(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
) -> Result<Option<ChangeInPlay>, Ruled> {
    let (slice, chord) = (context.slice, context.chord);
    let Some(bass) = slice.bass() else { return Ok(before) };
    let states_other = states_another_chord(slice, chord);
    if let Some(change) = before {
        return match (states_other, bass.midi == change.bass || !bass.attacked) {
            (false, _) => Ok(None),
            (true, true) => Ok(Some(change)),
            (true, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    if !states_other {
        return Ok(None);
    }
    let previous = previous_bass(context.slices, context.index, bass);
    let is_step_or_held =
        previous.is_some_and(|previous| matches!(motion(&previous, bass), Motion::Same | Motion::Step(_)));
    match is_step_or_held || !bass.attacked {
        true => Ok(Some(ChangeInPlay { bass: bass.midi })),
        false => Err(Ruled::ChangeByLeap),
    }
}

/// Returns the note the bass came from: the note before it in its own line, or where its line enters after
/// silence, the lowest note of the slice before.
fn previous_bass(slices: &[Slice], index: usize, bass: &SliceNote) -> Option<SliceNote> {
    match previous_in_line(slices, index, bass) {
        Adjacent::Note { slice, index } => Some(slices[slice].notes[index]),
        _ => index.checked_sub(1).and_then(|i| slices[i].bass()).copied(),
    }
}

/// Returns whether the notes sounding in the slice state a chord other than `chord`: a note outside it is
/// struck, and the notes sounding hold a whole triad, as spelled, with a note outside it. A seventh above the
/// chord's root counts as no note outside it, since a seventh heard for part of the chord, member or passing,
/// changes no chord (Kostka, Payne and Almén 2023, p. 219), and the leading-tone triad it makes with the upper
/// notes of a dominant is no change of chord either (p. 102; decision 11).
pub fn states_another_chord(slice: &Slice, chord: Chord) -> bool {
    let sevenths = [chord.root - 2, chord.root + 5].map(pitch_class);
    let is_seventh = |tpc: Tpc| sevenths.contains(&pitch_class(tpc));
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    let is_dominant = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let leading_tone_triad = is_on(Alternative::DominantChange) && is_dominant;
    let is_outside_triad = |root: Tpc, quality: Quality, tpc: Tpc| {
        let is_leading = leading_tone_triad && quality == Quality::Diminished && root == chord.root + 4;
        is_outside(tpc) || (is_leading && chord.member_index_enharmonic(tpc).is_none())
    };
    let struck_outside = |tpc: Tpc| is_outside(tpc) || (leading_tone_triad && is_seventh(tpc));
    if !slice.notes.iter().any(|note| note.attacked && struck_outside(note.tpc)) {
        return false;
    }
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let shares_two = |members: &mut dyn Iterator<Item = Tpc>| {
        members.filter(|&tpc| chord.member_index_enharmonic(tpc).is_some()).count() >= 2
    };
    slice.notes.iter().any(|root| {
        TRIADS.iter().any(|&quality| {
            let mut members = quality.template().iter().map(|interval| root.tpc + interval);
            let is_held_through = is_on(Alternative::ChangeShared) && shares_two(&mut members.clone());
            members.clone().all(sounds)
                && members.any(|tpc| is_outside_triad(root.tpc, quality, tpc))
                && !is_held_through
        })
    })
}
