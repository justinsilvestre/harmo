//! Whether the notes leave out a member a chord cannot do without, or sound one of its members altered.
//!
//! The third or fifth of a triad or seventh chord may be left out (Kostka, Payne and Almén 2023, pp. 82, 121,
//! 224), and a triad whose root has not sounded is held as an unsettled reading of the members heard, since
//! "either analysis is correct" for IV against ii6 without its root (p. 122). But "neither root nor 7th can be
//! omitted without losing the flavor of the seventh chord" (p. 224), so a seventh chord is not in play until
//! both have sounded. A member's letter sounding altered rules the chord out, as F♯ does D minor: where the
//! chord would enter, whether or not the member itself sounds; as the chord goes on, unless the member sounds
//! with it, where the altered note is a chromatic tone beside the member, however spelled, or unless its own
//! line passes through it or turns on it by step, as a chromatic passing or neighbor tone does (G–G♯–A over C
//! major; KPA p. 187): the note is then a nonchord tone, not the member altered.
//!
//! The fifth that may be left out is the perfect fifth. An augmented triad whose fifth has not sounded has the
//! notes of the major triad on its root, which "E♭–G, fifth not heard" names as one unsettled reading
//! (docs/design/listener-state.md, principles 1 and 2): its raised fifth is the member that identifies it, so it is
//! not in play until that member has sounded.
//!
//! For the root, seventh and raised fifth, the members heard are those of the state; the notes up to the look-ahead past
//! the slice count too, since the look-ahead is the point at which a moment is reported, and a seventh that
//! sounds by then is heard as part of the chord from its start (p. 219).

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::{Tpc, letter_index};
use crate::rules::chord::nonchord_tone::{NonchordKind, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::score::slicing::SliceNote;
use crate::theory::chord::Quality;

/// The member whose absence rules a chord out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Missing {
    Root,
    Seventh,
    /// The raised fifth of an augmented triad.
    Fifth,
    /// A member whose letter sounds altered.
    Altered,
}

/// Returns the member whose absence rules the context's chord out at its slice, if any.
pub fn missing(context: &ChordSliceContext) -> Option<Missing> {
    let slices = context.slices;
    let until = slices[context.index].start + LOOK_AHEAD;
    let ahead: Vec<Tpc> = slices[context.index..]
        .iter()
        .take_while(|slice| slice.start <= until)
        .flat_map(|slice| slice.notes.iter().map(|note| note.tpc))
        .collect();
    let chord = context.chord;
    let is_spelled =
        |member: usize, tpc: Tpc| context.members_heard & 1 << member != 0 || ahead.contains(&tpc);
    let members: Vec<Tpc> = chord.members().collect();
    if is_seventh_chord(chord.quality) {
        if !is_spelled(0, members[0]) {
            return Some(Missing::Root);
        }
        if !is_spelled(3, members[3]) {
            return Some(Missing::Seventh);
        }
    }
    if chord.quality == Quality::Augmented && !is_spelled(2, members[2]) {
        return Some(Missing::Fifth);
    }
    let is_chromatic_tone = |note: &&SliceNote| {
        let line = NoteLine::of(slices, context.index, note);
        let kind = line.kind(false, false);
        matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone))
    };
    let judged = context
        .slice
        .notes
        .iter()
        .filter(|note| context.is_opening || (note.attacked && !is_chromatic_tone(note)));
    let sounds = |tpc: Tpc| context.slice.notes.iter().any(|note| note.tpc == tpc);
    let is_altered = |heard: Tpc| {
        let against = |&tpc: &Tpc| letter_index(heard) == letter_index(tpc) && heard != tpc;
        members.iter().filter(|&&tpc| context.is_opening || !sounds(tpc)).any(against)
    };
    judged.map(|note| note.tpc).any(is_altered).then_some(Missing::Altered)
}

fn is_seventh_chord(quality: Quality) -> bool {
    use Quality::*;
    matches!(
        quality,
        DominantSeventh
            | MinorSeventh
            | MajorSeventh
            | DiminishedSeventh
            | HalfDiminishedSeventh
            | MinorMajorSeventh
    )
}
