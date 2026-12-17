//! Whether the notes leave out a member a chord cannot do without, or sound one of its members altered.
//!
//! The third or fifth of a triad or seventh chord may be left out (Kostka, Payne and Almén 2023, pp. 82, 121,
//! 224), and a triad whose root has not sounded is held as an unsettled reading of the members heard, since
//! "either analysis is correct" for IV against ii6 without its root (p. 122). But "neither root nor 7th can be
//! omitted without losing the flavor of the seventh chord" (p. 224), so a seventh chord is not in play until
//! both have sounded. A member's letter sounding altered rules the chord out where the member itself does not
//! sound with it, as F♯ does D minor: the altered note takes the member's place. Where the chord would enter, that
//! holds whether or not the note is a nonchord tone of some kind, since the chord the altered note would leave out
//! is not stated; as the chord goes on, a note whose own line passes through it or turns on it by step is a
//! chromatic passing or neighbor tone (G–G♯–A over C major; KPA p. 187), not the member altered. Where the member
//! sounds with it, the altered note is a note outside the chord like any other, judged by its kind
//! (`unresolved`): a nonchord tone is "a tone, either diatonic or chromatic, that is not a member of the chord"
//! (KPA p. 185), of any kind, and an accented one "appears at the very start of the chord" (Burstein
//! and Straus 2016, p. 128), as D♯ passing from E to C♯ over D major's root. A note is read by its pitch here, as
//! by the listener, who "is entirely unaware of the enharmonic spelling" (KPA p. 404): a note enharmonic with a
//! member is that member, and a member sounds however it is spelled.
//!
//! The fifth that may be left out is the perfect fifth. An augmented triad whose fifth has not sounded has the
//! notes of the major triad on its root, which "E♭–G, fifth not heard" names as one unsettled reading
//! (docs/design/listener-state.md, principles 1 and 2): its raised fifth is the member that identifies it, so it is
//! not in play until that member has sounded.
//!
//! For the root, seventh and raised fifth, the members heard are those of the state; the notes up to the look-ahead past
//! the slice count too, since the look-ahead is the point at which a moment is reported, and a seventh that
//! sounds by then is heard as part of the chord from its start (p. 219). Either counts only where it sounds while the
//! chord itself is stated: not while another chord the notes state is in play over it (`change`), as a neighbor
//! chord over a pedal, nor at its first slice where the notes there state another chord. A note sounding there
//! belongs to the chord the notes state; the chord goes on through it only as the coarser analysis of a passing or
//! neighbor chord or a pedal point (decision 9), and "in identifying the underlying harmony, these embellishing
//! tones may be ignored" (B&S p. 128). So A–C–E–G is not in play over C–E–G held on a pedal C whose A sounds only
//! in the neighbor chord F–A–C.

use super::change;
use crate::engine::chord::hooks::{ChordSliceContext, SegmentTexture};
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::heard::lagged_slice;
use crate::pitch::{Tpc, letter_index, pitch_class};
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
    /// A seventh chord's root and seventh, each heard, but never together: at one slice or within one turn of a
    /// figure (decision 39).
    Apart,
}

/// Returns the member whose absence rules the context's chord out at its slice, if any, given the change in
/// play after the slice (`change`).
pub fn missing(context: &ChordSliceContext, change: Option<ChangeInPlay>) -> Option<Missing> {
    let chord = context.chord;
    let members: Vec<Tpc> = chord.members().collect();
    if let Some(missing) = identifying_missing(context, change, &members) {
        return Some(missing);
    }
    let is_chromatic_tone = |note: &&SliceNote| {
        let line = NoteLine::of(context.slices, context.index, note);
        let kind = line.kind(false, false);
        matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone))
    };
    let sounds = |tpc: Tpc| context.slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(tpc));
    let against = |heard: Tpc| move |&tpc: &Tpc| letter_index(heard) == letter_index(tpc) && heard != tpc;
    let judged = context.slice.notes.iter().filter(|note| {
        let is_member = chord.member_index_enharmonic(note.tpc).is_some();
        let is_struck = context.is_opening || note.attacked;
        is_struck && !is_member && (context.is_opening || !is_chromatic_tone(note))
    });
    let is_altered = |heard: Tpc| members.iter().filter(|&&tpc| !sounds(tpc)).any(against(heard));
    let altered = judged.map(|note| note.tpc).any(is_altered);
    if !altered && fires::is_on() && was_altered(context, &members) {
        fires::print("altered", context.slice.start, context.slice.start, None);
    }
    altered.then_some(Missing::Altered)
}

/// Returns the member that identifies the chord, a seventh chord's root or seventh or an augmented triad's raised
/// fifth, that has not sounded while the chord itself is stated, by the slice or up to the look-ahead, if any.
fn identifying_missing(
    context: &ChordSliceContext,
    change: Option<ChangeInPlay>,
    members: &[Tpc],
) -> Option<Missing> {
    let needed: &[(usize, Missing)] = match context.chord.quality {
        quality if is_seventh_chord(quality) => &[(0, Missing::Root), (3, Missing::Seventh)],
        Quality::Augmented => &[(2, Missing::Fifth)],
        _ => return None,
    };
    let heard = match context.is_opening && change.is_some() {
        true => 0,
        false => context.members_heard,
    };
    let ahead = stated_ahead(context, change);
    let is_spelled = |member: usize| heard & 1 << member != 0 || ahead.contains(&members[member]);
    let mut missing = needed.iter().find(|(member, _)| !is_spelled(*member)).map(|&(_, missing)| missing);
    let is_together_needed = is_seventh_chord(context.chord.quality) && !is_on(Alternative::SeventhApart);
    if let Some(texture) = context.texture.filter(|_| is_together_needed) {
        missing = match heard_together(context, texture, change, (members[0], members[3])) {
            Some(_) => None,
            None => Some(missing.unwrap_or(Missing::Apart)),
        };
    }
    if missing.is_some() && fires::is_on() && was_stated(context, members, needed) {
        fires::print_chord("seventh_stated", context.slice.start, context.chord);
    }
    missing
}

/// Reports whether the identifying members had sounded as the test read them before only the slices where the
/// chord itself is stated counted: the members heard by the state, and every note up to the look-ahead.
fn was_stated(context: &ChordSliceContext, members: &[Tpc], needed: &[(usize, Missing)]) -> bool {
    let slices = context.slices;
    let until = slices[context.index].start + LOOK_AHEAD;
    let ahead = slices[context.index..].iter().take_while(|slice| slice.start <= until);
    let sounds = |tpc: Tpc| ahead.clone().any(|slice| slice.notes.iter().any(|note| note.tpc == tpc));
    needed.iter().all(|&(member, _)| context.members_heard & 1 << member != 0 || sounds(members[member]))
}

/// Returns the notes sounding from the context's slice up to the look-ahead past it, at the slices where the chord
/// itself is stated (`stated_slices`).
fn stated_ahead(context: &ChordSliceContext, change: Option<ChangeInPlay>) -> Vec<Tpc> {
    let notes = |index: usize| context.slices[index].notes.iter().map(|note| note.tpc);
    stated_slices(context, change).into_iter().flat_map(notes).collect()
}

/// Returns the slices from the context's slice up to the look-ahead past it where the chord itself is stated: where
/// no other chord the notes state is in play over it after the slice, the change followed as the state follows it
/// (`change::follow`), and up to where the notes rule the chord out by a change.
fn stated_slices(context: &ChordSliceContext, change: Option<ChangeInPlay>) -> Vec<usize> {
    let slices = context.slices;
    let until = slices[context.index].start + LOOK_AHEAD;
    let mut stated: Vec<usize> = change.is_none().then_some(context.index).into_iter().collect();
    let mut in_play = change;
    for index in (context.index + 1..slices.len()).take_while(|&i| slices[i].start <= until) {
        let next = ChordSliceContext::at(slices, index, context.chord, false).over(context.held_bass);
        let Ok(after) = change::follow(&next, in_play) else { break };
        if after.is_none() {
            stated.push(index);
        }
        in_play = after;
    }
    stated
}

/// Returns a slice, up to the look-ahead, where the seventh chord's root and seventh, as spelled, are heard
/// together, at the slice or within one turn of a figure (`TextureAnalysis::together_at`; decision 39): from where the
/// segment began through the context's slice, unless the slice opens the segment where the notes state another
/// chord, and at the slices after it where the chord itself is stated (`stated_slices`).
fn heard_together(
    context: &ChordSliceContext,
    texture: SegmentTexture,
    change: Option<ChangeInPlay>,
    (root, seventh): (Tpc, Tpc),
) -> Option<usize> {
    let slices = context.slices;
    let report = lagged_slice(slices, context.index, LOOK_AHEAD);
    let is_set_aside = context.is_opening && change.is_some();
    let past = (texture.segment_start..=context.index).filter(|_| !is_set_aside);
    let ahead = stated_slices(context, change).into_iter().filter(|&index| index > context.index);
    let has = |group: &[SliceNote], tpc: Tpc| group.iter().any(|note| note.tpc == tpc);
    let is_together = |at: usize| {
        let groups = texture.analysis.together_at(slices, at, report);
        groups.iter().any(|group| has(group, root) && has(group, seventh))
    };
    past.chain(ahead).find(|&at| is_together(at))
}

/// Reports whether a member's letter sounded altered as the test read it before notes were judged by pitch and
/// by kind beside a member sounding: at the chord's first slice, any note on a member's letter unless a chromatic
/// passing or neighbor tone beside the member; as it goes on, a note struck on the letter of a member not
/// sounding as spelled.
fn was_altered(context: &ChordSliceContext, members: &[Tpc]) -> bool {
    let is_chromatic_tone = |note: &&SliceNote| {
        let kind = NoteLine::of(context.slices, context.index, note).kind(false, false);
        matches!(kind, Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone))
    };
    let sounds = |tpc: Tpc| context.slice.notes.iter().any(|note| note.tpc == tpc);
    let against = |heard: Tpc| move |&tpc: &Tpc| letter_index(heard) == letter_index(tpc) && heard != tpc;
    let beside_member = |note: &&SliceNote| members.iter().filter(|&&tpc| sounds(tpc)).any(against(note.tpc));
    let judged = context.slice.notes.iter().filter(|note| match context.is_opening {
        true => !(beside_member(note) && is_chromatic_tone(note)),
        false => note.attacked && !is_chromatic_tone(note),
    });
    let is_altered =
        |heard: Tpc| members.iter().filter(|&&tpc| context.is_opening || !sounds(tpc)).any(against(heard));
    judged.map(|note| note.tpc).any(is_altered)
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
