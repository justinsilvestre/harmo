//! The key at the opening (docs/design/listener-state.md, "The key at the opening"): while no sign has settled a
//! history's key, a member of the chord it hears outside the key's scale rules it out (`rules::key::opening`), and a sign of one key
//! settles the opening reading on it, so that the other opening keys heard over the same chords leave play. On trial
//! (`Alternative::FirstChordKey`), the key of the first chord is held beside them as a key held.

use super::state::ListenerState;
use crate::engine::search::pending::PendingKeyHypothesis;
use crate::memory::key::play::KeyPlay;
use crate::rules::key::opening::{fits_opening, holds_notes};
use crate::score::slicing::Slice;
use crate::theory::key::Key;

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

/// Drops the opening readings that the chord heard at the slice or a sign of another key rule out, given the keys that signs
/// have settled the opening reading on so far, and adds those settled at the slice. Where the notes would rule out
/// every hypothesis, the scale test is set aside, as the elimination model undoes such a step
/// (Temperley 2001, p. 169). A sign is heard in the notes, not in one history: once a history's key is settled,
/// every opening reading of that key is settled with it, and the opening readings of other keys leave play.
pub fn rule_out(stated: Vec<Stated>, slice: &Slice, settled: &mut Vec<Key>) -> (Vec<Stated>, RuledOut) {
    let is_opening = |s: &Stated| s.1.0.play.opening;
    let is_first = |s: &Stated| s.1.0.play.opening && s.1.0.play.first;
    let holds = |s: &Stated| fits_opening(s.1.0.play.established, s.1.0.chord, slice);
    let fits = |s: &Stated| !is_opening(s) || is_first(s) || holds(s);
    let undone = !stated.is_empty() && !stated.iter().any(fits);
    for s in stated.iter().filter(|s| s.1.1.opening && !is_opening(s)) {
        if !settled.contains(&s.1.0.play.established) {
            settled.push(s.1.0.play.established);
        }
    }
    let mut ruled = RuledOut { undone, ..RuledOut::default() };
    let mut kept = Vec::with_capacity(stated.len());
    for mut s in stated {
        let is_settled = settled.contains(&s.1.0.play.established);
        if !undone && !fits(&s) {
            ruled.by_scale += 1;
        } else if is_opening(&s) && !is_first(&s) && !settled.is_empty() && !is_settled {
            ruled.by_sign += 1;
        } else if is_first(&s) && !settled.is_empty() {
            super::fires::print_first("first_chord_settled", slice, s.1.0.play.established);
            // The key of the first chord stays held once another opening reading is settled.
            s.1.0.play.opening = false;
            s.1.0.play.first = false;
            kept.push(s);
        } else {
            if is_first(&s) && !undone && !holds(&s) {
                super::fires::print_first("first_chord_scale", slice, s.1.0.play.established);
            }
            if is_opening(&s) && !undone && !holds_notes(s.1.0.play.established, slice) {
                super::fires::print_first("opening_chord_tones", slice, s.1.0.play.established);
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
