//! Which mode of a key the notes hold in play: a chord is named in the parallel mode of a key in play only while
//! that mode has taken over (docs/design/listener-state.md, "Applied chords, a return, relative and parallel keys").
//!
//! The third degree tells the two modes apart: in minor, "scale degrees 6̂ and 7̂ each have two versions ... which
//! means that the raised 3̂ is the only scale degree that can be borrowed in a minor key" (Kostka, Payne and Almén
//! 2023, p. 357). A mode, once it has taken over, lasts until the other mode's third returns: in Haydn's op. 9 no. 2
//! "the minor mode takes over in m. 31, and major is not reestablished until the arrival of the D♮ in m. 36", and
//! "because B♭ is the tonal center throughout, this is not a modulation" (p. 362).

use crate::pitch::Tpc;
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};
use std::cell::RefCell;
use std::collections::HashMap;

/// The mode whose third was heard last, by the tonic and the slice, for the slices of one identity.
type Memo = ((usize, usize), HashMap<(Tpc, usize), Option<Mode>>);

/// Whether a minor key's major third is pending, by the tonic and the slice, for the slices of one identity.
type PendingMemo = ((usize, usize), HashMap<(Tpc, usize), bool>);

thread_local! {
    static HEARD: RefCell<Memo> = RefCell::new(((0, 0), HashMap::new()));
    static PENDING: RefCell<PendingMemo> = RefCell::new(((0, 0), HashMap::new()));
}

/// Reports whether the notes up to slice `index` hold `key`'s mode in play beside `in_play`, the key in play on the
/// same tonic: it is `in_play`'s own mode, or the third of `key`'s mode was heard after the other mode's third.
pub fn holds_mode(key: Key, in_play: Key, slices: &[Slice], index: usize) -> bool {
    key.mode == in_play.mode || mode_heard_last(key.tonic, slices, index) == Some(key.mode)
}

/// Returns the mode of the key on `tonic` whose third sounded last up to slice `index`, alone, without the other
/// mode's third beside it; none where neither has.
pub fn mode_heard_last(tonic: Tpc, slices: &[Slice], index: usize) -> Option<Mode> {
    let identity = (slices.as_ptr() as usize, slices.len());
    HEARD.with(|heard| {
        let mut heard = heard.borrow_mut();
        if heard.0 != identity {
            *heard = (identity, HashMap::new());
        }
        let memo = &mut heard.1;
        let last = index.min(slices.len().saturating_sub(1));
        let mut scanned = Vec::new();
        let mut found = None;
        for at in (0..=last).rev() {
            if let Some(&mode) = memo.get(&(tonic, at)) {
                found = mode;
                break;
            }
            scanned.push(at);
            if let Some(mode) = third_sounding(tonic, &slices[at]) {
                found = Some(mode);
                break;
            }
        }
        for at in scanned {
            memo.insert((tonic, at), found);
        }
        found
    })
}

/// Returns the mode whose third above `tonic` sounds in the slice without the other mode's third.
fn third_sounding(tonic: Tpc, slice: &Slice) -> Option<Mode> {
    let has = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    match (has(tonic + 4), has(tonic - 3)) {
        (true, false) => Some(Mode::Major),
        (false, true) => Some(Mode::Minor),
        _ => None,
    }
}

/// Reports whether, up to slice `index`, the minor key on `tonic` has heard its major third with nothing since to
/// show the minor mode going on: neither its own third nor its sixth has sounded after it, and no new group has begun
/// after it. Its major tonic triad so heard is the Picardy third or V/iv (`rules::key::in_play::picardy_over`) until
/// a chord off the tonic shows otherwise.
pub fn major_third_pending(tonic: Tpc, slices: &[Slice], index: usize) -> bool {
    let identity = (slices.as_ptr() as usize, slices.len());
    PENDING.with(|pending| {
        let mut pending = pending.borrow_mut();
        if pending.0 != identity {
            *pending = (identity, HashMap::new());
        }
        let memo = &mut pending.1;
        let last = index.min(slices.len().saturating_sub(1));
        let known = (0..=last).rev().find(|at| memo.contains_key(&(tonic, *at)));
        let mut now = known.is_some_and(|at| memo[&(tonic, at)]);
        for at in known.map_or(0, |at| at + 1)..=last {
            now = match marks(tonic, &slices[at]) {
                Some(Mode::Major) => true,
                Some(Mode::Minor) => false,
                None => now && !begins_group(slices, at),
            };
            memo.insert((tonic, at), now);
        }
        now
    })
}

/// Returns the mode a slice marks for a minor key on `tonic`: major where its major third sounds without its minor
/// third, minor where its minor third or minor sixth sounds without the major third.
fn marks(tonic: Tpc, slice: &Slice) -> Option<Mode> {
    let has = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    match (has(tonic + 4), has(tonic - 3) || has(tonic - 4)) {
        (true, false) => Some(Mode::Major),
        (false, true) => Some(Mode::Minor),
        _ => None,
    }
}
