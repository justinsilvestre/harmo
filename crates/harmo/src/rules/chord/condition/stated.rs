//! Whether the notes leave out a member a chord cannot do without, or sound one of its members altered.
//!
//! The third or fifth of a triad or seventh chord may be left out (Kostka, Payne and Almén 2023, pp. 82, 121,
//! 224), and a triad whose root has not sounded is held as an unsettled reading of the members heard, since
//! "either analysis is correct" for IV against ii6 without its root (p. 122). But "neither root nor 7th can be
//! omitted without losing the flavor of the seventh chord" (p. 224), so a seventh chord is not in play until
//! both have sounded. A member's letter sounding altered while the member itself has not sounded rules the
//! chord out, as F♯ does D minor.
//!
//! The members heard are those of the state; the notes up to the look-ahead past the slice count too, since
//! the look-ahead is the point at which a moment is reported, and a seventh that sounds by then is heard as
//! part of the chord from its start (p. 219).

use crate::engine::chord::hooks::ChordSliceContext;
use crate::pitch::{Tpc, letter_index, pitch_class};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::theory::chord::Quality;

/// The member whose absence rules a chord out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Missing {
    Root,
    Seventh,
    /// A member that has not sounded while its letter sounds altered.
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
    let is_sounded = |member: usize, tpc: Tpc| {
        context.members_heard & 1 << member != 0 || ahead.iter().any(|&a| pitch_class(a) == pitch_class(tpc))
    };
    let judged = context.slice.notes.iter().filter(|note| context.is_opening || note.attacked);
    let mut altered =
        judged.flat_map(|note| members.iter().enumerate().map(move |member| (note.tpc, member)));
    altered
        .any(|(heard, (member, &tpc))| {
            letter_index(heard) == letter_index(tpc)
                && pitch_class(heard) != pitch_class(tpc)
                && !is_sounded(member, tpc)
        })
        .then_some(Missing::Altered)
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
