//! A chord named in a key out of play (docs/design/listener-state.md, "Another key in play"): a history names its
//! chords in a key in play, either the key held or the local tonic beside it, so that once the music goes on in the
//! key held, a history that still names its chords in the local key leaves play, and once a cadence confirms the
//! local key, a history that still names them in the key before leaves play. A parallel key is a change of mode,
//! not a modulation (Kostka, Payne and Almén 2023, p. 300), so a key in play names chords in the other mode too,
//! but only where that mode has taken over (`rules::key::mode`).
//!
//! Where every chord the notes leave is named only in a key out of play, as an augmented sixth chord of A minor
//! is in E major, the test is set aside: a chord "very unlikely" in the key held is itself a sign of the key that
//! names it (Kostka, Payne and Almén 2023, p. 371), as the elimination model of the key undoes a step that would
//! eliminate every key (Temperley 2001, p. 169).
//!
//! The chord at which the music goes on in the key held, ending the local tonic's span, is named in the key held,
//! not in the local tonic it ends.
//!
//! A common chord may be named in the new key before its sign, where the sign is heard within the look-ahead
//! (decision 6): the common chord "itself does not signal the modulation but just smooths it out" (p. 304). The
//! chords after it are named in the new key until the sign brings that key into play, since the change is placed
//! "somewhere among the common chords before the sign": a history that begins a chord in another key while the new
//! key is still out of play leaves play there, its sign not having come.

use super::opening::{InOpening, Stated};
use crate::engine::decision::{Decided, Kept, Passed, Reason, found, stops};
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::evidence::Fits;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::{KeyPlay, Locals};
use crate::rules::grounds::{ChordHeld, HeardNote};
use crate::rules::key::mode::{ThirdHeard, mode_taken_over};
use crate::rules::key::opening::note_outside_so_far;
use crate::rules::key::sign::{has_accidental_ahead, is_diatonic_chord};
use crate::score::slicing::Slice;
use crate::theory::chord::Chord;
use crate::theory::key::Key;

/// While the opening reading is held, a chord is named only in a key whose scale holds the notes heard so far, the
/// keys that reading is ("a key whose scale holds the notes heard so far", docs/design/listener-state.md, "The key at
/// the opening"); where no key's scale holds them, every history is out by this and none is dropped, which undoes the
/// step "that would eliminate every key" (Temperley 2001, p. 169).
///
/// The chord at which a sign settles the opening reading is named in the key it settles on, the key that sign is of
/// ("the first sign settles the opening reading on its key", docs/design/listener-state.md, "The key at the
/// opening"), not in the opening readings it leaves behind.
///
/// Drops the hypotheses whose chord is named in a key out of play, unless that
/// would drop every hypothesis. Where the chord opens on slice `index`, it may be named in a key in play before it
/// or after it; at a later slice of the chord, only in a key in play now, since a history names its chords in a key
/// in play, and once that key's span has ended, a history that still names the chord in it leaves play. A history
/// whose chord before was named in a key out of play, as a common chord before the sign of that key, leaves play
/// where it begins a chord in another key with that key still out of play (`bears_out_pivot`).
pub fn rule_out<K>(
    pending: &Pending,
    stated: Kept<Stated, K>,
    moment: &Moment,
) -> Decided<Stated, (K, NamedIn), OutOfPlay> {
    let decide = |stated: &Stated| {
        let why = named_in_play(pending, stated, moment)?;
        bears_out_pivot(moment, stated)?;
        Ok(why)
    };
    stated.then(decide, Some(NamedIn::NoneInPlay))
}

/// Returns every reason that drops a hypothesis by the key it names its chord in, in the order in which `rule_out`
/// tests for them, for the trace.
pub fn all_dropping(pending: &Pending, moment: &Moment, stated: &Stated) -> Vec<OutOfPlay> {
    let named = named_in_play(pending, stated, moment).err();
    named.into_iter().chain(bears_out_pivot(moment, stated).err()).collect()
}

/// Why a hypothesis goes on after the tests of a slice: by its chord, by its opening key and by the key it names its chord in.
pub type WhyNamed = ((Fits, InOpening), NamedIn);

/// The hypotheses that name their chords in a key they may, each with the reasons.
pub type Named = Kept<Stated, WhyNamed>;

/// Why a hypothesis may name its chord in the key it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedIn {
    /// No sign has settled the opening reading, and the key's scale holds every note so far.
    OpeningScale,
    /// The hypothesis holds an opening reading after the slice though none before it.
    Opening,
    /// The chord opens at the slice, and the key was in play before it.
    InPlayBefore,
    /// The key is in play after the slice.
    InPlay,
    /// The chord is common to the key and the key held, and a note of the key foreign to the key held sounds within
    /// the look-ahead.
    SignAhead,
    /// Every hypothesis names its chord in a key out of play, so the test is set aside.
    NoneInPlay,
    /// The key came into play while the chord sounds, and the chord is named anew in it
    /// (`answers::name_in_keys_brought_in`).
    BroughtIn,
    /// A unit test switched off the test that kept the chord from being named so.
    #[cfg(test)]
    SwitchedOff,
}

impl Passed for NamedIn {
    #[cfg(test)]
    const SWITCHED_OFF: NamedIn = NamedIn::SwitchedOff;
}

/// Why a hypothesis is dropped by the key it names its chord in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutOfPlay {
    /// No sign has settled the opening reading, and the key's scale lacks a note heard so far: the first such is given.
    OpeningKeyLacks(HeardNote),
    /// The key is not in play.
    NotInPlay(NotInPlay),
    /// The chord before was named in a key whose sign has not come, and this chord begins in another key.
    PivotUnborne(PivotUnborne),
}

/// The keys in play that a key was compared with, and by what it is none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotInPlay {
    /// The key held after the slice, and the local tonics possible beside it.
    pub held: Key,
    pub locals: Locals,
    /// A key in play on the same tonic, in the other mode, where there is one.
    pub other_mode: Option<OtherMode>,
    /// Whether the key was in play before the slice, as a local tonic whose span the chord ends.
    pub ended: bool,
    /// Why the chord is no common chord named before the sign of the key. `None` where a sign settles the opening reading at
    /// the slice, since the chord is then named in the key settled.
    pub not_common: Option<NotCommon>,
}

/// A key in play whose other mode has not taken over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherMode {
    pub in_play: Key,
    /// The third heard last on its tonic, that of the mode in play; `None` where neither third has been heard alone.
    pub third: Option<ThirdHeard>,
}

/// Why a chord is not heard as a common chord before the sign of a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotCommon {
    /// The key doesn't have the chord.
    NotInKey,
    /// The key held doesn't have it.
    NotInHeld,
    /// No note that the key has and the key held lacks sounds within the look-ahead.
    NothingAhead,
}

/// A chord named in a key that is still out of play as the next chord begins in another key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PivotUnborne {
    pub named: Key,
    pub chord: ChordHeld,
}

impl Reason for OutOfPlay {
    fn rule(&self) -> &'static str {
        match self {
            OutOfPlay::OpeningKeyLacks(_) => "key.opening_lacks",
            OutOfPlay::NotInPlay(_) => "key.in_play",
            OutOfPlay::PivotUnborne(_) => "key.pivot_unborne",
        }
    }
}

/// Tests whether a hypothesis names its chord in a key in play.
fn named_in_play(
    pending: &Pending,
    (hypothesis, (state, before)): &Stated,
    moment: &Moment,
) -> Result<NamedIn, OutOfPlay> {
    let (slices, index) = (moment.slices, moment.index);
    let (key, after) = (state.function.key, state.play);
    let start = pending.segment(hypothesis).heard.start as usize;
    let opens = start == index;
    let names = |play: &KeyPlay| named_in_mode((play.established, play.locals), key, (slices, index));
    let not_in_play = |other_mode, ended, not_common| {
        let (held, locals) = (after.established, after.locals);
        OutOfPlay::NotInPlay(NotInPlay { held, locals, other_mode, ended, not_common })
    };
    if before.opening && !after.opening {
        return match names(&after) {
            Ok(()) => Ok(NamedIn::InPlay),
            Err(other_mode) => found(None, || not_in_play(other_mode, false, None)),
        };
    }
    if before.opening && after.opening {
        let outside = note_outside_so_far(key, slices, index);
        if outside.is_some() && super::fires::is_on() {
            super::fires::print("opening_out_of_scale", slices[start].start, slices[index].start, Some(key));
        }
        return match outside {
            None => Ok(NamedIn::OpeningScale),
            Some(note) => found(None, || OutOfPlay::OpeningKeyLacks(note)),
        };
    }
    if after.opening {
        return Ok(NamedIn::Opening);
    }
    let ended = opens && names(before).is_ok() && ends_span(before, after, key);
    if opens && names(before).is_ok() && !ended {
        return Ok(NamedIn::InPlayBefore);
    }
    let Err(other_mode) = names(&after) else { return Ok(NamedIn::InPlay) };
    let not_common = common_before_sign((state.chord, key), after.established, (slices, index)).err();
    if not_common.is_some() && super::fires::is_on() {
        let kind = match opens {
            _ if before.holds(key) && names(before).is_err() || after.holds(key) => Some("mode_not_in_play"),
            true if before.holds(key) => Some("name_in_key_ended"),
            false if before.holds(key) => Some("name_in_key_lapsed"),
            _ => None,
        };
        if let Some(kind) = kind {
            super::fires::print(kind, slices[start].start, slices[index].start, Some(key));
        }
    }
    match not_common {
        None => Ok(NamedIn::SignAhead),
        why => found(None, || not_in_play(other_mode, ended, why)),
    }
}

/// Tests whether a chord is common to a key and the key held, with a note of the key foreign to the key held within the
/// look-ahead.
fn common_before_sign(
    (chord, key): (Chord, Key),
    held: Key,
    (slices, index): (&[Slice], usize),
) -> Result<(), NotCommon> {
    if !is_diatonic_chord(chord, key) {
        return Err(NotCommon::NotInKey);
    }
    if !is_diatonic_chord(chord, held) {
        return Err(NotCommon::NotInHeld);
    }
    has_accidental_ahead(held, key, slices, index).then_some(()).ok_or(NotCommon::NothingAhead)
}

/// Tests that a hypothesis does not leave a pivot unborne (`pivot_unborne`).
fn bears_out_pivot(moment: &Moment, stated: &Stated) -> Result<(), OutOfPlay> {
    stops(pivot_unborne(moment, stated).map(OutOfPlay::PivotUnborne))
}

/// Returns the chord before that of a hypothesis, where the hypothesis begins a chord in another key than it, where it was named
/// in a key out of play (`pivot_pending`) that is still out of play: the common chord named before the sign of a key
/// that the sign has not brought in (decision 6).
fn pivot_unborne(moment: &Moment, (hypothesis, (state, _)): &Stated) -> Option<PivotUnborne> {
    if !opens_after(hypothesis) || state.play.opening {
        return None;
    }
    let at = (moment.slices, moment.index);
    let named = pivot_pending(moment.layers, hypothesis.parent, at)?;
    let chord = ChordHeld::of(&moment.layers.segment(hypothesis.parent).heard);
    let unborne = named != state.function.key && !names_in_mode(&state.play, named, at);
    if unborne && super::fires::is_on() {
        let start = moment.slices[chord.start].start;
        super::fires::print("pivot_unborne", start, moment.slices[moment.index].start, Some(named));
    }
    unborne.then_some(PivotUnborne { named, chord })
}

/// Returns the key that the chord of a hypothesis stored at the slice before `at` is named in, where that key is
/// out of play there and the chord was not begun there in a key in play before it: a chord named in a key that only
/// the sign of that key ahead keeps it named in, as a common chord before the sign (decision 6), which the chord
/// after it must bear out. `None` for a chord named in a key in play, or while no key is held.
pub fn pivot_pending(layers: &Layers, last: KeyHypothesisId, at: (&[Slice], usize)) -> Option<Key> {
    if last == KeyHypothesisId::NONE {
        return None;
    }
    let segment = layers.segment(last);
    let named = segment.function.key;
    let is_out = |hypothesis: KeyHypothesisId| {
        let keys =
            (hypothesis != KeyHypothesisId::NONE).then(|| layers.key_memory.keys_now(hypothesis)).flatten();
        keys.is_some_and(|keys| !keys.play.opening && !names_in_mode(&keys.play, named, at))
    };
    let opened_there = segment.heard.start as usize + 1 >= at.1;
    let kept_by_sign_ahead = !opened_there || is_out(layers.key.get(last).previous);
    (is_out(last) && kept_by_sign_ahead).then_some(named)
}

/// Reports whether a hypothesis begins a chord after its parent.
fn opens_after(hypothesis: &PendingKeyHypothesis) -> bool {
    hypothesis.parent != KeyHypothesisId::NONE && hypothesis.parent == hypothesis.previous
}

/// Reports whether a key in play names chords in `key`'s mode at slice `index`: its tonic is the tonic of a key in
/// play, in that key's mode or in the other mode where that mode has taken over (`rules::key::mode`).
fn names_in_mode(play: &KeyPlay, key: Key, at: (&[Slice], usize)) -> bool {
    named_in_mode((play.established, play.locals), key, at).is_ok()
}

/// Tests what `names_in_mode` reports, given the key held and the local tonics beside it. Where they don't name the chord, returns the key in play on the tonic of `key` whose other mode has
/// not taken over, if there is one.
pub fn named_in_mode(
    (held, locals): (Key, Locals),
    key: Key,
    (slices, index): (&[Slice], usize),
) -> Result<(), Option<OtherMode>> {
    let mut other = None;
    let keys = std::iter::once(held).chain(locals.keys());
    for in_play in keys.filter(|in_play| in_play.tonic == key.tonic) {
        match mode_taken_over(key, in_play, slices, index) {
            Ok(()) => return Ok(()),
            Err(third) => other = other.or(Some(OtherMode { in_play, third })),
        }
    }
    Err(other)
}

/// Reports whether the chord ends the span of the local tonic `key` with the music going on in the key held: the
/// key in play before it is no longer in play after it, and no other key has replaced it. Such a chord is a chord of
/// the key held, not of the local tonic ("a chord K has and X lacks", docs/design/listener-state.md), so it is not
/// named in the local key.
fn ends_span(before: &KeyPlay, after: KeyPlay, key: Key) -> bool {
    let was_local = before.locals.has_tonic(key.tonic);
    let ended = after.locals.may_be_none() && !after.locals.has_tonic(key.tonic);
    was_local && ended && after.established.tonic == before.established.tonic
}
