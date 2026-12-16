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
//! (decision 6): the common chord "itself does not signal the modulation but just smooths it out" (p. 304).

use super::opening::Stated;
use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::engine::search::pending::Pending;
use crate::memory::key::play::KeyPlay;
use crate::rules::key::mode::holds_mode;
use crate::rules::key::sign::{has_accidental_ahead, is_diatonic_chord};
use crate::score::slicing::Slice;
use crate::theory::key::Key;

/// Drops the hypotheses whose chord is named in a key out of play, and returns how many were dropped, unless that
/// would drop every hypothesis. Where the chord opens on slice `index`, it may be named in a key in play before it
/// or after it; at a later slice of the chord, only in a key in play now, since a history names its chords in a key
/// in play, and once that key's span has ended, a history that still names the chord in it leaves play.
pub fn rule_out(
    pending: &Pending,
    stated: Vec<Stated>,
    (slices, index): (&[Slice], usize),
) -> (Vec<Stated>, usize) {
    let before = stated.len();
    let in_play: Vec<bool> = stated.iter().map(|s| is_in_play(pending, s, (slices, index))).collect();
    if !in_play.contains(&true) {
        return (stated, 0);
    }
    let kept: Vec<Stated> =
        stated.into_iter().zip(in_play).filter_map(|(s, kept)| kept.then_some(s)).collect();
    let dropped = before - kept.len();
    (kept, dropped)
}

fn is_in_play(
    pending: &Pending,
    (hypothesis, (state, before)): &Stated,
    (slices, index): (&[Slice], usize),
) -> bool {
    let (key, after) = (state.function.key, state.play);
    let start = pending.segment(hypothesis).heard.start as usize;
    let opens = start == index;
    let judged_at_opening = is_on(Alternative::KeyJudgedAtOpening);
    let names = |play: &KeyPlay| names_in_mode(play, key, (slices, index));
    let held_before = (opens || judged_at_opening)
        && names(before)
        && !(ends_span(before, after, key) && !is_on(Alternative::NameInKeyEnded));
    if (!opens && judged_at_opening) || before.opening || after.opening || held_before || names(&after) {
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

/// Reports whether a key in play names chords in `key`'s mode at slice `index`: its tonic is the tonic of a key in
/// play, in that key's mode or in the other mode where that mode has taken over (`rules::key::mode`).
fn names_in_mode(play: &KeyPlay, key: Key, (slices, index): (&[Slice], usize)) -> bool {
    if is_on(Alternative::ModeByTonic) {
        return play.holds(key);
    }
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
