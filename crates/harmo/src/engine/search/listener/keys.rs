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

use super::opening::Stated;
use crate::engine::layers::Layers;
use crate::engine::model::KeyHypothesisId;
use crate::engine::moment::Moment;
use crate::engine::search::pending::{Pending, PendingKeyHypothesis};
use crate::memory::key::play::KeyPlay;
use crate::rules::key::mode::holds_mode;
use crate::rules::key::opening::holds_notes_so_far;
use crate::rules::key::sign::{has_accidental_ahead, is_diatonic_chord};
use crate::score::slicing::Slice;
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
/// Drops the hypotheses whose chord is named in a key out of play, and returns how many were dropped, unless that
/// would drop every hypothesis. Where the chord opens on slice `index`, it may be named in a key in play before it
/// or after it; at a later slice of the chord, only in a key in play now, since a history names its chords in a key
/// in play, and once that key's span has ended, a history that still names the chord in it leaves play. A history
/// whose chord before was named in a key out of play, as a common chord before the sign of that key, leaves play
/// where it begins a chord in another key with that key still out of play (`leaves_pivot_unborne`).
pub fn rule_out(pending: &Pending, stated: Vec<Stated>, moment: &Moment) -> (Vec<Stated>, usize) {
    let before = stated.len();
    let in_play: Vec<bool> =
        stated.iter().map(|s| is_in_play(pending, s, moment) && !leaves_pivot_unborne(moment, s)).collect();
    if !in_play.contains(&true) {
        return (stated, 0);
    }
    if super::trace::is_on() {
        note_why_out(pending, &stated, &in_play, moment);
    }
    let kept: Vec<Stated> =
        stated.into_iter().zip(in_play).filter_map(|(s, kept)| kept.then_some(s)).collect();
    let dropped = before - kept.len();
    (kept, dropped)
}

/// The slice at which the history of a hypothesis began: the opening of the piece, or the slice after one where every
/// history would have ended, where the search began again beside the keys held (`listener::key_held`).
fn began_at(pending: &Pending, layers: &Layers, hypothesis: &PendingKeyHypothesis) -> usize {
    let mut began = pending.segment(hypothesis).heard.start as usize;
    let mut id = hypothesis.parent;
    while id != KeyHypothesisId::NONE {
        let stored = layers.key.get(id);
        began = layers.chord.get(stored.reads).unit.start as usize;
        id = stored.parent;
    }
    began
}

/// Reports whether the key's scale holds every note heard from slice `began` to slice `index`: the notes an opening
/// reading has heard, where the search began again after the opening (`began_at`).
fn holds_notes_since(key: Key, (slices, index): (&[Slice], usize), began: usize) -> bool {
    slices[began..=index].iter().all(|slice| crate::rules::key::opening::holds_notes(key, slice))
}

/// Notes for the trace why each hypothesis left out names its chord in a key out of play: a key the opening reading's
/// scale does not hold, a key out of play, or a common chord's key whose sign has not come.
fn note_why_out(pending: &Pending, stated: &[Stated], in_play: &[bool], moment: &Moment) {
    for (s, _) in stated.iter().zip(in_play).filter(|(_, kept)| !**kept) {
        let (before, after) = (s.1.1, s.1.0.play);
        let fate = match is_in_play(pending, s, moment) {
            true => super::trace::Fate::PivotUnborne,
            false if before.opening && after.opening => super::trace::Fate::OpeningKeyLacks,
            false => super::trace::Fate::KeyOutOfPlay,
        };
        super::trace::note(&s.0, fate);
    }
}

fn is_in_play(pending: &Pending, (hypothesis, (state, before)): &Stated, moment: &Moment) -> bool {
    let (slices, index) = (moment.slices, moment.index);
    let (key, after) = (state.function.key, state.play);
    let start = pending.segment(hypothesis).heard.start as usize;
    let opens = start == index;
    let names = |play: &KeyPlay| names_in_mode(play, key, (slices, index));
    let held_before = opens && names(before) && !ends_span(before, after, key);
    if before.opening && !after.opening {
        return names(&after);
    }
    if before.opening && after.opening {
        let held = holds_notes_so_far(key, slices, index)
            || holds_notes_since(key, (slices, index), began_at(pending, moment.layers, hypothesis));
        if !held && super::fires::is_on() {
            super::fires::print("opening_out_of_scale", slices[start].start, slices[index].start, Some(key));
        }
        return held;
    }
    if before.opening || after.opening || held_before || names(&after) {
        return true;
    }
    let held = after.established;
    let in_play = is_diatonic_chord(state.chord, key)
        && is_diatonic_chord(state.chord, held)
        && has_accidental_ahead(held, key, slices, index);
    if !in_play && super::fires::is_on() {
        let kind = match opens {
            _ if before.holds(key) && !names(before) || after.holds(key) => Some("mode_not_in_play"),
            true if before.holds(key) => Some("name_in_key_ended"),
            false if before.holds(key) => Some("name_in_key_lapsed"),
            _ => None,
        };
        if let Some(kind) = kind {
            super::fires::print(kind, slices[start].start, slices[index].start, Some(key));
        }
    }
    in_play
}

/// Reports whether a hypothesis begins a chord in another key than the chord before it, where that chord was named
/// in a key out of play (`pivot_pending`) that is still out of play: the common chord named before the sign of a key
/// that the sign has not brought in (decision 6).
fn leaves_pivot_unborne(moment: &Moment, (hypothesis, (state, _)): &Stated) -> bool {
    if !opens_after(hypothesis) || state.play.opening {
        return false;
    }
    let at = (moment.slices, moment.index);
    let Some(named) = pivot_pending(moment.layers, hypothesis.parent, at) else { return false };
    let unborne = named != state.function.key && !names_in_mode(&state.play, named, at);
    if unborne && super::fires::is_on() {
        let start = moment.slices[moment.layers.segment(hypothesis.parent).heard.start as usize].start;
        super::fires::print("pivot_unborne", start, moment.slices[moment.index].start, Some(named));
    }
    unborne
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
fn names_in_mode(play: &KeyPlay, key: Key, (slices, index): (&[Slice], usize)) -> bool {
    let mut keys = std::iter::once(play.established).chain(play.locals.keys());
    keys.any(|in_play| in_play.tonic == key.tonic && holds_mode(key, in_play, slices, index))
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
