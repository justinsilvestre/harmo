//! Where the chord changes (decision 9 of docs/design/listener-state.md): once the notes state another chord,
//! the reading that hears the chord before going on is ruled out, unless the other chord is a passing or
//! neighbor chord, "that involve[s] a passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330),
//! or lies over a pedal point (Kostka, Payne and Almén 2023, p. 210). A bass that comes to the other chord by
//! leap is neither. Where it came by step, or is held, a change is in play until the return of the chord
//! before settles the other as embellishing it (KPA pp. 137, 140); a bass that moves on before the chord
//! returns shows the other chord lies not between two statements of the chord before. The other chord goes on
//! until the chord before returns, not only while all its notes sound: its notes may go on one at a time, as
//! "some (or all) of the chord tones may appear in succession" (B&S p. 125). The chord returns where no note of
//! the other chord outside it still sounds and a member of its own that the other lacks sounds.
//!
//! Which held basses are pedals is a setting (`Pedal`): any held bass, as before, or, with `listener_pedal_root`
//! on, only one that is not the root of a chord the notes state over it, since a pedal is the root of the chord
//! it prolongs (Caplin 1998, p. 25; Aldwell, Schachter and Cadwallader 2019, p. 407). A held bass that is the
//! root of the chord over it is that chord's bass, and the chord held leaves play as over a bass that moved: in
//! a cadential six-four going to V over a held G, the tonic is let go once G–B–D is whole.
//!
//! The notes may also state another chord at a chord's first slice. The chord has then not been stated, so the
//! other chord lies between no two statements of it; it may still be the chord heard, its arrival delayed by
//! accented embellishing tones: "the complete harmony might appear only when the embellishment resolves to the
//! chord tone" (B&S p. 285), as the cadential six-four's sixth and fourth resolve over the dominant's root
//! (KPA p. 135), and at a cadence the new chord "begins as soon as the tonic note is reached in the bass", the
//! notes above being suspensions or retardations (KPA pp. 198, 211). In each the embellishments resolve over the
//! chord's own bass. So a change is in play from the first slice until the chord's own members sound without
//! the other chord's, which settles the chord, and the bass moving first rules the chord out: it never arrived
//! over its bass.
//! Whether the other chord is still stated is read from the notes sounding, struck or held, since a chord held
//! on has not given way to the one it embellished.

use super::Ruled;
use crate::engine::chord::hooks::ChordSliceContext;
use crate::engine::chord::listening::ChangeInPlay;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::listener::fires;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::chord::nonchord_tone::{Motion, motion};
use crate::score::lines::{Adjacent, previous_in_line};
use crate::score::slicing::{Slice, SliceNote};
use crate::theory::chord::{Chord, Quality};

/// The triads, by quality.
const TRIADS: [Quality; 4] = [Quality::Major, Quality::Minor, Quality::Diminished, Quality::Augmented];

/// Which held basses keep the chord held over another chord the notes state, as over a pedal point (decision 9).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pedal {
    /// Any held bass.
    #[default]
    AnyHeldBass,
    /// A held bass that is not the root of the chord stated over it (`listener_pedal_root`): a pedal "contains
    /// the root of the prolonged harmony" (Caplin 1998, p. 25), so a bass that is the root of the chord over it
    /// is that chord's, not a pedal of the chord held.
    NotRootOfOther,
    /// Beside that, only a held bass that is the root of the chord held (`listener_pedal_own_root`), the open
    /// point of decision 9: the bass of a pedal is "almost always the root of the basic chord" (Aldwell, Schachter
    /// and Cadwallader 2019, p. 407).
    OwnRootOnly,
}

impl Pedal {
    /// Returns the test the settings switch on.
    pub fn switched() -> Pedal {
        match (is_on(Alternative::PedalRoot), is_on(Alternative::PedalOwnRoot)) {
            (_, true) => Pedal::OwnRootOnly,
            (true, false) => Pedal::NotRootOfOther,
            (false, false) => Pedal::AnyHeldBass,
        }
    }

    /// Reports whether a held bass of pitch class `bass` keeps `chord` held under the triads stated over it.
    fn keeps(self, chord: Chord, bass: u16, stated: Stated) -> bool {
        let is_own_root = pitch_class(chord.root) as u16 == bass;
        match self {
            Pedal::AnyHeldBass => true,
            Pedal::NotRootOfOther => stated.roots & 1 << bass == 0,
            Pedal::OwnRootOnly => stated.roots & 1 << bass == 0 && is_own_root,
        }
    }
}

/// Returns the change in play after the context's slice, given the one in play before it, or why the notes
/// rule the chord out, with the pedal test the settings switch on.
pub fn follow(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
) -> Result<Option<ChangeInPlay>, Ruled> {
    follow_by(context, before, Pedal::switched())
}

/// Returns the change in play after the context's slice, as `follow` does, with the pedal test given.
pub fn follow_by(
    context: &ChordSliceContext,
    before: Option<ChangeInPlay>,
    pedal: Pedal,
) -> Result<Option<ChangeInPlay>, Ruled> {
    let (slice, chord) = (context.slice, context.chord);
    let Some(bass) = slice.bass() else { return Ok(before) };
    let class = bass.midi.rem_euclid(12) as u16;
    if let Some(change) = before {
        let other = another_chord(slice, chord, false);
        let is_held = bass.midi == change.bass || !bass.attacked;
        let returns = other.is_none() && returns(slice, chord, change.other);
        let ends_pedal = change.over_pedal && is_held && other.is_some_and(|o| !pedal.keeps(chord, class, o));
        if ends_pedal {
            fired(context, pedal);
            return Err(Ruled::ChangeOverRoot);
        }
        let members = other.map_or(0, |other| other.members);
        return match (returns, is_held) {
            (true, _) => Ok(None),
            (false, true) => Ok(Some(ChangeInPlay { other: change.other | members, ..change })),
            (false, false) => Err(Ruled::ChangeNotReturned),
        };
    }
    let Some(other) = another_chord(slice, chord, true) else { return Ok(None) };
    let previous = previous_bass(context.slices, context.index, bass);
    let is_struck_again = previous.is_some_and(|previous| matches!(motion(&previous, bass), Motion::Same));
    let is_step = previous.is_some_and(|previous| matches!(motion(&previous, bass), Motion::Step(_)));
    let is_held = is_struck_again || !bass.attacked;
    if is_held && !pedal.keeps(chord, class, other) {
        fired(context, pedal);
        return Err(Ruled::ChangeOverRoot);
    }
    let over_pedal = is_held && pedal != Pedal::AnyHeldBass;
    match is_step || is_held {
        true => {
            Ok(Some(ChangeInPlay { bass: bass.midi, from_start: false, other: other.members, over_pedal }))
        }
        false => Err(Ruled::ChangeByLeap),
    }
}

/// Prints where the pedal test rules out a chord that any held bass would keep, with `HARMO_LISTENER_FIRES` set.
fn fired(context: &ChordSliceContext, pedal: Pedal) {
    let kind = match pedal {
        Pedal::OwnRootOnly => "pedal_own_root",
        _ => "pedal_root",
    };
    if fires::is_on() {
        fires::print_chord(kind, context.slice.start, context.chord);
    }
}

/// Returns the change in play at a chord's first slice: where the notes sounding there state another chord.
pub fn enter(context: &ChordSliceContext) -> Option<ChangeInPlay> {
    let bass = context.slice.bass()?;
    let other = another_chord(context.slice, context.chord, false)?;
    Some(ChangeInPlay { bass: bass.midi, from_start: true, other: other.members, over_pedal: false })
}

/// Returns whether the notes of the slice bring `chord` back after the other chord, whose members' pitch
/// classes are `other`: no note of the other chord outside `chord` still sounds, and a member of `chord` that
/// the other chord lacks sounds. A note the two share does not tell them apart, so it brings neither back.
fn returns(slice: &Slice, chord: Chord, other: u16) -> bool {
    let class = |note: &SliceNote| 1u16 << pitch_class(note.tpc);
    let is_member = |note: &SliceNote| chord.member_index_enharmonic(note.tpc).is_some();
    let is_outside = |note: &SliceNote| !is_member(note) && !is_seventh_of(chord, note.tpc);
    let lingers = slice.notes.iter().any(|note| is_outside(note) && other & class(note) != 0);
    let comes_back = slice.notes.iter().any(|note| is_member(note) && other & class(note) == 0);
    !lingers && comes_back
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
    another_chord(slice, chord, true).is_some()
}

/// Returns whether the notes sounding in the slice, struck or held, hold a whole triad, as spelled, with a note
/// outside `chord`, as `states_another_chord` reads them.
pub fn sounds_another_chord(slice: &Slice, chord: Chord) -> bool {
    another_chord(slice, chord, false).is_some()
}

/// The triads the notes sounding in a slice state against a chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Stated {
    /// The pitch classes of their members, as a set of bits.
    members: u16,
    /// The pitch classes of their roots, as a set of bits.
    roots: u16,
}

/// Returns the triads that the notes sounding in the slice state against `chord`, as `states_another_chord`
/// reads them, or `None` where they state none.
fn another_chord(slice: &Slice, chord: Chord, needs_struck: bool) -> Option<Stated> {
    let is_seventh = |tpc: Tpc| is_seventh_of(chord, tpc);
    let is_outside = |tpc: Tpc| chord.member_index_enharmonic(tpc).is_none() && !is_seventh(tpc);
    let is_dominant = matches!(chord.quality, Quality::Major | Quality::DominantSeventh);
    let leading_tone_triad = is_on(Alternative::DominantChange) && is_dominant;
    let is_outside_triad = |root: Tpc, quality: Quality, tpc: Tpc| {
        let is_leading = leading_tone_triad && quality == Quality::Diminished && root == chord.root + 4;
        is_outside(tpc) || (is_leading && chord.member_index_enharmonic(tpc).is_none())
    };
    let struck_outside = |tpc: Tpc| is_outside(tpc) || (leading_tone_triad && is_seventh(tpc));
    if !slice.notes.iter().any(|note| (note.attacked || !needs_struck) && struck_outside(note.tpc)) {
        return None;
    }
    let sounds = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let shares_two = |members: &mut dyn Iterator<Item = Tpc>| {
        members.filter(|&tpc| chord.member_index_enharmonic(tpc).is_some()).count() >= 2
    };
    let (mut classes, mut roots) = (0u16, 0u16);
    for root in &slice.notes {
        for &quality in &TRIADS {
            let members = quality.template().iter().map(|interval| root.tpc + interval);
            let is_held_through = is_on(Alternative::ChangeShared) && shares_two(&mut members.clone());
            let is_stated = members.clone().all(sounds)
                && members.clone().any(|tpc| is_outside_triad(root.tpc, quality, tpc))
                && !is_held_through;
            if is_stated {
                classes |= members.fold(0, |set, tpc| set | 1 << pitch_class(tpc));
                roots |= 1 << pitch_class(root.tpc);
            }
        }
    }
    (classes != 0).then_some(Stated { members: classes, roots })
}

/// Returns whether a pitch lies a minor or major seventh above the chord's root.
fn is_seventh_of(chord: Chord, tpc: Tpc) -> bool {
    [chord.root - 2, chord.root + 5].map(pitch_class).contains(&pitch_class(tpc))
}
