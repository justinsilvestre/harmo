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
//! sounds by then is heard as part of the chord from its start (p. 219).

use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, letter_index, pitch_class};
use crate::rules::chord::nonchord_tone::{NonchordKind, NoteLine};
use crate::rules::chord::ornament_figure::LOOK_AHEAD;
use crate::rules::grounds::{HeardNote, NoteInLine};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::Quality;

/// What the notes leave out of a chord that it can't do without.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unstated {
    /// The member has not sounded by the slice, nor up to the look-ahead past it.
    Silent { missing: Missing, member: Tpc },
    /// The member does not sound at the slice, and its letter sounds altered there, in the note given. As the chord goes on,
    /// the notes before and after that note tell that it is no chromatic passing or neighbor tone. Where the chord would
    /// enter its line is not read, and only the note is given.
    Altered { member: Tpc, by: NoteInLine },
}

impl Unstated {
    pub fn missing(&self) -> Missing {
        match self {
            Unstated::Silent { missing, .. } => *missing,
            Unstated::Altered { .. } => Missing::Altered,
        }
    }

    /// The member of the chord that is missing.
    pub fn member(&self) -> Tpc {
        match self {
            Unstated::Silent { member, .. } | Unstated::Altered { member, .. } => *member,
        }
    }

    pub fn notes(&self) -> Vec<HeardNote> {
        match self {
            Unstated::Silent { .. } => Vec::new(),
            Unstated::Altered { by, .. } => by.notes().collect(),
        }
    }
}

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

/// Returns what the context's chord can't do without and the notes leave out at its slice, if anything.
pub fn missing(context: &ChordSliceContext) -> Option<Unstated> {
    let chord = context.chord;
    let members: Vec<Tpc> = chord.members().collect();
    if let Some(missing) = identifying_missing(context, &members) {
        return Some(missing);
    }
    let sounds = |tpc: Tpc| context.slice.notes.iter().any(|note| pitch_class(note.tpc) == pitch_class(tpc));
    let against = |heard: Tpc| move |&tpc: &Tpc| letter_index(heard) == letter_index(tpc) && heard != tpc;
    let altered = context.slice.notes.iter().enumerate().find_map(|(place, note)| {
        let is_member = chord.member_index_enharmonic(note.tpc).is_some();
        let is_struck = context.is_opening || note.attacked;
        if !is_struck || is_member {
            return None;
        }
        let member = *members.iter().filter(|&&tpc| !sounds(tpc)).find(|&tpc| against(note.tpc)(tpc))?;
        Some(Unstated::Altered { member, by: no_chromatic_tone(context, (place, note))? })
    });
    if altered.is_none() && fires::is_on() && was_altered(context, &members) {
        fires::print("altered", context.slice.start, context.slice.start, None);
    }
    altered
}

/// Returns a note of the context's slice, given with its place there, unless it is a chromatic passing or neighbor tone as
/// the chord goes on. Its line is read only then.
fn no_chromatic_tone(context: &ChordSliceContext, (place, note): (usize, &SliceNote)) -> Option<NoteInLine> {
    let (slices, at) = (context.slices, (context.index, place));
    if context.is_opening {
        return Some(NoteInLine { note: HeardNote::at(slices, at), before: None, next: None });
    }
    let line = NoteLine::of(slices, context.index, note);
    let is_chromatic_tone =
        matches!(line.kind(false, false), Some(NonchordKind::PassingTone | NonchordKind::NeighboringTone));
    (!is_chromatic_tone).then(|| line.heard(slices, at))
}

/// Returns the member that identifies the chord, a seventh chord's root or seventh or an augmented triad's raised
/// fifth, that has not sounded by the slice or up to the look-ahead, if any.
fn identifying_missing(context: &ChordSliceContext, members: &[Tpc]) -> Option<Unstated> {
    let needed: &[(usize, Missing)] = match context.chord.quality {
        quality if is_seventh_chord(quality) => &[(0, Missing::Root), (3, Missing::Seventh)],
        Quality::Augmented => &[(2, Missing::Fifth)],
        _ => return None,
    };
    let is_heard =
        |member: usize| context.members_heard & 1 << member != 0 || sounds_ahead(context, members[member]);
    let silent = needed.iter().find(|(member, _)| !is_heard(*member));
    silent.map(|&(member, missing)| Unstated::Silent { missing, member: members[member] })
}

/// Reports whether a note spelled `tpc` sounds from the context's slice up to the look-ahead past it.
fn sounds_ahead(context: &ChordSliceContext, tpc: Tpc) -> bool {
    let ahead = &context.slices[context.index..=heard_ahead_to(context.slices, context.index)];
    ahead.iter().any(|slice| slice.notes.iter().any(|note| note.tpc == tpc))
}

/// Returns the last slice up to which a member that identifies a chord is looked for from slice `index`.
pub fn heard_ahead_to(slices: &[Slice], index: usize) -> usize {
    let until = slices[index].start + LOOK_AHEAD;
    let ahead = slices[index..].iter().take_while(|slice| slice.start <= until);
    index + ahead.count().saturating_sub(1)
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
