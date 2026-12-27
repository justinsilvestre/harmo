//! Whether a phrase ends at a moment, by conditions alone, in the search that holds a listener state
//! (docs/design/listener-state.md, "Phrase endings"). Nothing here weighs or compares.
//!
//! Whether a group that ends is a phrase or a subphrase is open, since "what sounds like a phrase to one listener might be a
//! subphrase to another listener" (Kostka, Payne and Almén 2023, p. 151), and so is whether a phrase must end with a cadence
//! (Caplin 2024, p. 17, note 27). An ending is offered in two places:
//!
//! - **At a perfect cadence that the notes bear out** (`readers::cadence::borne_out`): "the cadence would usually be the final
//!   event in the group" (Caplin 2024, p. 16), and "a significant grouping discontinuity must be manifest for us not to hear a
//!   PAC" (p. 211). So it ends a phrase where it arrives, unless it follows a silence or a fermata: the tonic then groups
//!   forward (p. 169).
//! - **Where the music stops:** on the last onset before all the voices fall silent or a fermata ends, when the next onset
//!   begins a new group (Temperley 2001, p. 68; `rules::key::group_boundary::begins_group`), and on the last onset of the piece
//!   (p. 71).
//!
//! No other cadence ends a phrase by itself, since "harmonies alone do not determine where cadences occur" (Burstein and
//! Straus 2016, p. 114). An imperfect cadence often comes in the middle of a phrase. A dominant ends one as a half cadence only
//! where "the subsequent event is heard to initiate a new group" (Caplin 2024, p. 102), and the only sign of that read here is
//! that the music stops.

use crate::heard::Heard;
use crate::readers::cadence::CadenceKind;
use crate::readers::cadence::borne_out::{borne_out, follows_break};
use crate::readers::cadence::judgment::Judgment;
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;

/// How far past an onset `begins_group` hears, in quarter notes.
const LOOK_AHEAD: f64 = 2.0;
const EPSILON: f64 = 1e-6;

/// Reports whether a line of chords, given with the judgments of its cadences, ends a phrase at the moment heard. A cadence
/// counts once the music heard reaches `lag` quarter notes past its arrival.
pub fn is_ending(heard: &Heard, judgments: &[Judgment], lag: f64) -> bool {
    let slices = heard.slices();
    let is_judged = |slice: usize| heard.is_over() || heard.end() > slices[slice].start + lag + EPSILON;
    let judged = judgments.iter().filter(|judgment| is_judged(judgment.cadence().slice));
    ends_phrase(heard, arrives_perfectly(slices, judged, heard.now()))
}

/// Returns whether one of the cadences judged is perfect and arrives at slice `now` by the notes.
fn arrives_perfectly<'j>(
    slices: &[Slice],
    judgments: impl Iterator<Item = &'j Judgment>,
    now: usize,
) -> bool {
    let near = judgments.map(Judgment::cadence).filter(|c| c.kind == CadenceKind::Pac && c.slice >= now);
    near.take(1).any(|c| borne_out(slices, c.slice, (c.kind, c.key)).is_ok_and(|slice| slice == now))
}

/// Returns whether a reading ends a phrase at the moment, given whether a perfect cadence that it hears, and that the notes
/// bear out, arrives there.
pub fn ends_phrase(heard: &Heard, has_perfect_cadence: bool) -> bool {
    has_perfect_cadence && !follows_break(heard.slices(), heard.now()) || stops(heard, heard.now())
}

/// Reports whether `at` is the last onset before all the voices fall silent or a fermata ends and a new group begins, or the
/// last onset of the piece.
fn stops(heard: &Heard, at: usize) -> bool {
    let slices = heard.slices();
    if !has_onset(heard, at) {
        return false;
    }
    match (at + 1..slices.len()).find(|&next| has_onset(heard, next)) {
        Some(next) => {
            let is_break = |slice: usize| follows_break(slices, slice);
            group_heard_to_begin(heard, next) && (at + 1..=next).any(is_break)
        }
        None => heard.is_over(),
    }
}

/// Reports whether a new group begins at `at`, once the music heard reaches as far past it as that is judged.
pub fn group_heard_to_begin(heard: &Heard, at: usize) -> bool {
    let slices = heard.slices();
    let is_judged =
        heard.is_over() || slices.get(at).is_some_and(|s| s.start + LOOK_AHEAD <= heard.end() + EPSILON);
    is_judged && begins_group(slices, at)
}

fn has_onset(heard: &Heard, at: usize) -> bool {
    heard.slices().get(at).is_some_and(|slice| slice.notes.iter().any(|note| note.attacked))
}
