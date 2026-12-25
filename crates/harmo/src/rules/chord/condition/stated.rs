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
//! The root, seventh and raised fifth need not sound at once. Where one is silent the chord is held as not yet settled, as
//! long as those that have sounded are still heard (`gathered::last_heard`), and is ruled out where one has been left before
//! the others join it. No length of time bounds the wait. A member joins only while the chord itself is stated: not while
//! another chord the notes state is in play over it (`change`), as a neighbor chord over a pedal, since "in identifying the
//! underlying harmony, these embellishing tones may be ignored" (B&S p. 128).

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, letter_index, pitch_class};
use crate::rules::chord::gathered::{LeftBy, indispensable, last_heard};
use crate::rules::chord::nonchord_tone::{NonchordKind, NoteLine};
use crate::score::slicing::SliceNote;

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

impl Missing {
    /// Names a member that a chord cannot be heard without (`gathered::indispensable`) by its place from the root.
    fn member(place: usize) -> Missing {
        match place {
            0 => Missing::Root,
            2 => Missing::Fifth,
            _ => Missing::Seventh,
        }
    }
}

/// Returns whether the context's chord awaits a member that identifies it after its slice, given whether it did before and
/// the change in play after the slice (`change`), or the member whose absence rules it out.
pub fn awaits_member(
    context: &ChordSliceContext,
    awaited: bool,
    change: Option<ChangeInPlay>,
) -> Result<bool, Missing> {
    let members: Vec<Tpc> = context.chord.members().collect();
    let awaits = match awaited || context.is_opening {
        true => awaits_identifying(context, change, &members)?,
        false => false,
    };
    altered(context, &members).map_or(Ok(awaits), Err)
}

/// Returns whether a member that identifies the chord, a seventh chord's root or seventh or an augmented triad's raised
/// fifth, has yet to join the others, or the member missing where one that has sounded is no longer heard
/// (`gathered::last_heard`) or none has sounded.
fn awaits_identifying(
    context: &ChordSliceContext,
    change: Option<ChangeInPlay>,
    members: &[Tpc],
) -> Result<bool, Missing> {
    let needed = indispensable(context.chord.quality);
    let has_sounded = |member: &usize| context.members_heard & 1 << member != 0;
    let is_lost = |member: &usize| {
        let (at, is_member) = ((context.slices, context.index), |tpc: Tpc| tpc == members[*member]);
        has_sounded(member) && last_heard(at, context.chord, *member, is_member, LeftBy::StrongStep).is_none()
    };
    let silent = needed.iter().find(|member| !has_sounded(member));
    let lost = needed.iter().find(|member| is_lost(member));
    let none_has_sounded = needed.len() > 1 && !needed.iter().any(has_sounded);
    match silent.or(lost).filter(|_| lost.is_some() || none_has_sounded) {
        Some(&member) => Err(Missing::member(member)),
        None => Ok(silent.is_some() || !needed.is_empty() && change.is_some()),
    }
}

/// Returns `Missing::Altered` where a member's letter sounds altered in the member's place.
fn altered(context: &ChordSliceContext, members: &[Tpc]) -> Option<Missing> {
    let chord = context.chord;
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
    if !altered && fires::is_on() && was_altered(context, members) {
        fires::print("altered", context.slice.start, context.slice.start, None);
    }
    altered.then_some(Missing::Altered)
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
