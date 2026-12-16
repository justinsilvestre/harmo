//! Which mode of a key the notes hold in play: a chord is named in the parallel mode of a key in play only while
//! that mode has taken over (docs/design/listener-state.md, "Applied chords, a return, relative and parallel keys").
//!
//! The third degree tells the two modes apart: in minor, "scale degrees 6̂ and 7̂ each have two versions ... which
//! means that the raised 3̂ is the only scale degree that can be borrowed in a minor key" (Kostka, Payne and Almén
//! 2023, p. 357). A mode, once it has taken over, lasts until the other mode's third returns: in Haydn's op. 9 no. 2
//! "the minor mode takes over in m. 31, and major is not reestablished until the arrival of the D♮ in m. 36", and
//! "because B♭ is the tonal center throughout, this is not a modulation" (p. 362).
//!
//! In a minor key the raised third borrowed in its own tonic triad is the Picardy third, mixture in the minor key:
//! "the raised 3̂ in the tonic triad is called the Picardy third", and "the uppercase roman numeral I is enough to
//! indicate the mode mixture" (p. 357); "the only case in which a chord is 'borrowed' from the major mode for use in
//! minor is the Picardy third" (p. 381). So the major mode takes over from a minor key in play only where its third
//! sounds otherwise than in that triad, or in the same triad with its minor seventh, V7/iv, an applied chord named in
//! the minor key (p. 256).

use crate::engine::search::listener::alternative::{Alternative, is_on};
use crate::pitch::Tpc;
use crate::score::slicing::Slice;
use crate::theory::key::{Key, Mode};
use std::cell::RefCell;
use std::collections::HashMap;

/// The mode whose third was heard last, by the tonic, whether the minor key on it is in play, and the slice, for the
/// slices of one identity.
type Memo = ((usize, usize), HashMap<(Tpc, bool, usize), Option<Mode>>);

thread_local! {
    static HEARD: RefCell<Memo> = RefCell::new(((0, 0), HashMap::new()));
}

/// Reports whether the notes up to slice `index` hold `key`'s mode in play beside `in_play`, the key in play on the
/// same tonic: it is `in_play`'s own mode, or the third of `key`'s mode was heard after the other mode's third. Where
/// `in_play` is minor, its Picardy third is not the major mode's third.
pub fn holds_mode(key: Key, in_play: Key, slices: &[Slice], index: usize) -> bool {
    let picardy = in_play.mode == Mode::Minor && !is_on(Alternative::PicardyMajor);
    key.mode == in_play.mode || mode_heard_last(key.tonic, picardy, slices, index) == Some(key.mode)
}

/// Returns the mode of the key on `tonic` whose third sounded last up to slice `index`, alone, without the other
/// mode's third beside it; none where neither has. Where `picardy`, the major third heard in the major tonic triad,
/// alone or with its minor seventh, counts as neither.
fn mode_heard_last(tonic: Tpc, picardy: bool, slices: &[Slice], index: usize) -> Option<Mode> {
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
            if let Some(&mode) = memo.get(&(tonic, picardy, at)) {
                found = mode;
                break;
            }
            scanned.push(at);
            if let Some(mode) = third_sounding(tonic, picardy, &slices[at]) {
                found = Some(mode);
                break;
            }
        }
        for at in scanned {
            memo.insert((tonic, picardy, at), found);
        }
        found
    })
}

/// Returns the mode whose third above `tonic` sounds in the slice without the other mode's third; where `picardy`,
/// not the major mode for a slice whose notes all belong to the major tonic triad and its minor seventh.
fn third_sounding(tonic: Tpc, picardy: bool, slice: &Slice) -> Option<Mode> {
    let has = |tpc: Tpc| slice.notes.iter().any(|note| note.tpc == tpc);
    let tonic_chord = [tonic, tonic + 4, tonic + 1, tonic - 2];
    let borrowed = picardy && slice.notes.iter().all(|note| tonic_chord.contains(&note.tpc));
    match (has(tonic + 4), has(tonic - 3)) {
        (true, false) if borrowed => None,
        (true, false) => Some(Mode::Major),
        (false, true) => Some(Mode::Minor),
        _ => None,
    }
}
