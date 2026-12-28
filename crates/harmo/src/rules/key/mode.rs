//! Which mode of a key the notes hold in play: a chord is named in the parallel mode of a key in play only while
//! that mode has taken over (docs/design/listener-state.md, "Applied chords, a return, relative and parallel keys").
//!
//! The third degree tells the two modes apart: in minor, "scale degrees 6̂ and 7̂ each have two versions ... which
//! means that the raised 3̂ is the only scale degree that can be borrowed in a minor key" (Kostka, Payne and Almén
//! 2023, p. 357). A mode, once it has taken over, lasts until the other mode's third returns: in Haydn's op. 9 no. 2
//! "the minor mode takes over in m. 31, and major is not reestablished until the arrival of the D♮ in m. 36", and
//! "because B♭ is the tonal center throughout, this is not a modulation" (p. 362).

use crate::pitch::Tpc;
use crate::rules::grounds::HeardNote;
use crate::rules::key::group_boundary::begins_group;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

/// Which slices a memo is of: their address and number, and how many searches had begun when it was made. The address
/// alone does not tell, since the slices of another score may later lie where these did.
type Identity = (usize, usize, u64);

/// The third of a key heard, alone, and the mode that it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThirdHeard {
    pub mode: Mode,
    pub note: HeardNote,
}

/// The third that was heard last, by the tonic and the slice, for the slices of one identity.
type Memo = (Identity, HashMap<(Tpc, usize), Option<ThirdHeard>>);

/// What the notes have marked of a minor key's mode, by the tonic and the slice, for the slices of one identity.
type PendingMemo = (Identity, HashMap<(Tpc, usize), Marked>);

/// What the notes up to a slice have marked of a minor key's mode (`major_third_pending`, `third_raised`).
#[derive(Clone, Copy, Default)]
struct Marked {
    /// The major third has sounded, with neither the minor third nor the minor sixth since, nor a new group.
    pending: bool,
    /// The major third, so pending, began to sound where the last third heard was the minor third.
    raised: bool,
    /// The last third heard, alone.
    last_third: Option<Mode>,
}

thread_local! {
    static HEARD: RefCell<Memo> = RefCell::new(((0, 0, 0), HashMap::new()));
    static PENDING: RefCell<PendingMemo> = RefCell::new(((0, 0, 0), HashMap::new()));
}

/// How many searches have begun, on any thread.
static SEARCHES: AtomicU64 = AtomicU64::new(0);

/// Marks the beginning of a search, from which what was remembered of the slices of earlier searches is formed again.
pub fn begin_search() {
    SEARCHES.fetch_add(1, Ordering::Relaxed);
}

fn identity(slices: &[Slice]) -> Identity {
    (slices.as_ptr() as usize, slices.len(), SEARCHES.load(Ordering::Relaxed))
}

/// Reports whether the notes up to slice `index` hold `key`'s mode in play beside `in_play`, the key in play on the
/// same tonic: it is `in_play`'s own mode, or the third of `key`'s mode was heard after the other mode's third.
pub fn holds_mode(key: Key, in_play: Key, slices: &[Slice], index: usize) -> bool {
    mode_taken_over(key, in_play, slices, index).is_ok()
}

/// Tests what `holds_mode` reports. Where the mode has not taken over, returns the third heard last, that of the other
/// mode, or `None` where neither third has been heard alone.
pub fn mode_taken_over(
    key: Key,
    in_play: Key,
    slices: &[Slice],
    index: usize,
) -> Result<(), Option<ThirdHeard>> {
    if key.mode == in_play.mode {
        return Ok(());
    }
    match third_heard_last(key.tonic, slices, index) {
        Some(third) if third.mode == key.mode => Ok(()),
        third => Err(third),
    }
}

/// Returns the mode of the key on `tonic` whose third sounded last up to slice `index`, alone, without the other
/// mode's third beside it; none where neither has.
pub fn mode_heard_last(tonic: Tpc, slices: &[Slice], index: usize) -> Option<Mode> {
    third_heard_last(tonic, slices, index).map(|third| third.mode)
}

/// Returns the third by which `mode_heard_last` tells the mode, in the last slice where it sounds alone.
pub fn third_heard_last(tonic: Tpc, slices: &[Slice], index: usize) -> Option<ThirdHeard> {
    let identity = identity(slices);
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
            if let Some(&third) = memo.get(&(tonic, at)) {
                found = third;
                break;
            }
            scanned.push(at);
            if let Some(mode) = third_sounding(tonic, &slices[at]) {
                let third = if mode == Mode::Major { tonic + 4 } else { tonic - 3 };
                found = HeardNote::first(slices, [at], third).map(|note| ThirdHeard { mode, note });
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
    marked(tonic, slices, index).pending
}

/// Reports whether, up to slice `index`, the major third of the key on `tonic` is pending (`major_third_pending`)
/// and began to sound where the last third heard was the minor third: the third of a minor tonic raised, the Picardy
/// third, rather than the major mode going on.
pub fn third_raised(tonic: Tpc, slices: &[Slice], index: usize) -> bool {
    marked(tonic, slices, index).raised
}

/// Returns what the notes up to slice `index` have marked of the minor key on `tonic`'s mode.
fn marked(tonic: Tpc, slices: &[Slice], index: usize) -> Marked {
    let identity = identity(slices);
    PENDING.with(|pending| {
        let mut pending = pending.borrow_mut();
        if pending.0 != identity {
            *pending = (identity, HashMap::new());
        }
        let memo = &mut pending.1;
        let last = index.min(slices.len().saturating_sub(1));
        let known = (0..=last).rev().find(|at| memo.contains_key(&(tonic, *at)));
        let mut now = known.map_or(Marked::default(), |at| memo[&(tonic, at)]);
        for at in known.map_or(0, |at| at + 1)..=last {
            let pending = match marks(tonic, &slices[at]) {
                Some(Mode::Major) => true,
                Some(Mode::Minor) => false,
                None => now.pending && !begins_group(slices, at),
            };
            let raised = match (now.pending, pending) {
                (_, false) => false,
                (true, true) => now.raised,
                (false, true) => now.last_third == Some(Mode::Minor),
            };
            let last_third = third_sounding(tonic, &slices[at]).or(now.last_third);
            now = Marked { pending, raised, last_third };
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::test_layers::slice_of;

    #[test]
    fn a_new_search_reads_its_slices_anew_where_those_of_an_earlier_one_lay() {
        let mut slices = vec![slice_of(0.0, &[("C", 48), ("E", 64), ("G", 67)])];
        assert_eq!(mode_heard_last(0, &slices, 0), Some(Mode::Major));
        slices[0] = slice_of(0.0, &[("C", 48), ("Eb", 63), ("G", 67)]);
        begin_search();
        assert_eq!(mode_heard_last(0, &slices, 0), Some(Mode::Minor));
    }

    #[test]
    fn a_mode_that_has_not_taken_over_is_told_by_the_third_heard_last() {
        let slices = [slice_of(0.0, &[("C", 48), ("E", 64)]), slice_of(1.0, &[("C", 48), ("G", 67)])];
        begin_search();
        let (minor, major) = (Key::new(0, Mode::Minor), Key::new(0, Mode::Major));
        let third = mode_taken_over(minor, major, &slices, 1).unwrap_err().unwrap();
        assert_eq!((third.mode, third.note.slice(), third.note.note(&slices).midi), (Mode::Major, 0, 64));
    }
}
