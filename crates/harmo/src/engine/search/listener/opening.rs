//! The key at the opening (docs/design/listener-state.md, "The key at the opening"): while no sign has settled a
//! history's key, a note outside the key's scale rules it out (`rules::key::opening`), and a sign of one key
//! settles the opening reading on it, so that the other opening keys heard over the same chords leave play. On trial
//! (`Alternative::FirstChordKey`), the key of the first chord is held beside them as a key held.

use super::alternative::{Alternative, is_on};
use super::state::ListenerState;
use crate::engine::search::pending::PendingKeyHypothesis;
use crate::memory::key::play::KeyPlay;
use crate::rules::key::opening::{first_tonic, holds_notes_so_far, rules_out_at};
use crate::rules::key::sign::is_diatonic_chord;
use crate::score::slicing::Slice;
use crate::theory::chord::{Chord, Quality};
use crate::theory::key::{Key, Mode};

/// A proposed hypothesis with its listener state and the keys in play at the slice before.
pub type Stated = (PendingKeyHypothesis, (ListenerState, KeyPlay));

/// How many opening readings were ruled out at a slice.
#[derive(Clone, Copy, Debug, Default)]
pub struct RuledOut {
    /// By a note outside the key's scale.
    pub by_scale: usize,
    /// By a sign settling another key over the same chords.
    pub by_sign: usize,
    /// Whether the scale test was set aside because it would have ruled out every hypothesis.
    pub undone: bool,
    /// By naming the chord in a key out of play (`keys`).
    pub by_key: usize,
    /// Added, naming a chord anew in a key it brings into play (`answers::name_in_keys_brought_in`).
    pub named_anew: usize,
}

/// Drops the opening readings that the slice's notes or a sign of another key rule out, given the keys that signs
/// have settled the opening reading on so far, and adds those settled at the slice. Where the notes would rule out
/// every hypothesis, the scale test is set aside, as the elimination model undoes such a step
/// (Temperley 2001, p. 169). A sign is heard in the notes, not in one history: once a history's key is settled,
/// every opening reading of that key is settled with it, and the opening readings of other keys leave play.
pub fn rule_out(
    mut stated: Vec<Stated>,
    (slices, index): (&[Slice], usize),
    settled: &mut Vec<Key>,
) -> (Vec<Stated>, RuledOut) {
    let slice = &slices[index];
    let is_opening = |s: &Stated| s.1.0.play.opening;
    let is_first = |s: &Stated| s.1.0.play.opening && s.1.0.play.first;
    let fits =
        |s: &Stated| !is_opening(s) || is_first(s) || !rules_out_at(s.1.0.play.established, slices, index);
    let undone = !stated.is_empty() && !stated.iter().any(fits);
    if super::fires::is_on() && is_on(Alternative::OpeningChromaticTone) && !undone {
        print_chromatic_kept(&stated, (slices, index), &fits);
    }
    let tonicizing = match is_on(Alternative::OpeningTonicization) && settled.is_empty() {
        true => first_heard(&stated, (slices, index), &fits),
        false => None,
    };
    for s in stated.iter_mut().filter(|s| s.1.1.opening && !s.1.0.play.opening) {
        let key = s.1.0.play.established;
        if tonicizing.is_some_and(|first| tonicizes(first, key, (slices, index))) {
            if super::fires::is_on() {
                super::fires::print("opening_tonicization", slice.start, slice.start, Some(key));
            }
            s.1.0.play.opening = true;
            continue;
        }
        if !settled.contains(&key) {
            settled.push(key);
        }
    }
    let mut ruled = RuledOut { undone, ..RuledOut::default() };
    let mut kept = Vec::with_capacity(stated.len());
    for mut s in stated {
        let is_settled = settled.contains(&s.1.0.play.established);
        if !undone && !fits(&s) {
            ruled.by_scale += 1;
            super::trace::note(&s.0, super::trace::Fate::OpeningScale);
            super::trace::opening_out(s.1.0.play.established, slice);
        } else if is_opening(&s) && !is_first(&s) && !settled.is_empty() && !is_settled {
            ruled.by_sign += 1;
            super::trace::note(&s.0, super::trace::Fate::OpeningSettled);
        } else if is_first(&s) && !settled.is_empty() {
            super::fires::print_first("first_chord_settled", slice, s.1.0.play.established);
            // The key of the first chord stays held once another opening reading is settled.
            s.1.0.play.opening = false;
            s.1.0.play.first = false;
            kept.push(s);
        } else {
            if is_first(&s) && !undone && rules_out_at(s.1.0.play.established, slices, index) {
                super::fires::print_first("first_chord_scale", slice, s.1.0.play.established);
            }
            s.1.0.play.opening &= !is_settled;
            s.1.1.opening &= !settled.contains(&s.1.1.established);
            kept.push(s);
        }
    }
    if kept.is_empty() {
        return (Vec::new(), ruled);
    }
    (kept, ruled)
}

/// The opening reading still possible whose tonic triad sounded first with its root in the bass
/// (`rules::key::opening::first_tonic`), among those that the slice's notes leave possible: a "primacy factor"
/// at the beginning of a piece (Temperley 2001, p. 192).
fn first_heard(
    stated: &[Stated],
    (slices, index): (&[Slice], usize),
    fits: &dyn Fn(&Stated) -> bool,
) -> Option<Key> {
    let mut keys: Vec<Key> = stated
        .iter()
        .filter(|s| s.1.1.opening && s.1.0.play.opening && fits(s))
        .map(|s| s.1.0.play.established)
        .collect();
    keys.sort();
    keys.dedup();
    keys.into_iter()
        .filter_map(|key| first_tonic(key, slices, index).filter(|&at| at < index).map(|at| (at, key)))
        .min_by_key(|&(at, key)| (at, key))
        .map(|(_, key)| key)
}

/// Whether the tonic after its dominant that settles `key` is heard in the opening reading `first` as an applied
/// chord going to its goal: `key`'s tonic triad is a diatonic chord of `first`, and `key`'s leading tone lies
/// outside `first`'s scale. An applied chord "has tonicized" its goal, "but a change of tonic has not taken place"
/// (Kostka, Payne and Almén 2023, p. 256). The key settled must still hold the notes so far, to stay an opening
/// reading.
fn tonicizes(first: Key, key: Key, (slices, index): (&[Slice], usize)) -> bool {
    let quality = if key.mode == Mode::Major { Quality::Major } else { Quality::Minor };
    first != key
        && is_diatonic_chord(Chord::new(key.tonic, quality), first)
        && !first.is_scale_tone(key.tonic + 5)
        && holds_notes_so_far(key, slices, index)
}

/// Prints each opening reading that a chromatic tone heard in it leaves possible where the notes sounding at the
/// slice lie outside its scale (`Alternative::OpeningChromaticTone`).
fn print_chromatic_kept(
    stated: &[Stated],
    (slices, index): (&[Slice], usize),
    fits: &dyn Fn(&Stated) -> bool,
) {
    use crate::rules::key::opening::holds_notes;
    let mut keys: Vec<Key> = stated
        .iter()
        .filter(|s| s.1.0.play.opening && !s.1.0.play.first && fits(s))
        .map(|s| s.1.0.play.established)
        .filter(|&key| !holds_notes(key, &slices[index]))
        .collect();
    keys.sort();
    keys.dedup();
    for key in keys {
        super::fires::print("opening_chromatic_keeps", slices[index].start, slices[index].start, Some(key));
    }
}
