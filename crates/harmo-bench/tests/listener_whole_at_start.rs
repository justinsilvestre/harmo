//! A chord whose members all sound at its first slice is stated there, though another triad sounds with it (decision
//! 30 of docs/design/listener-state.md; `rules::chord::condition::change::enter`), checked on the real score. It
//! reads the corpus in `data/` and passes without it.

use harmo::engine::chord::hooks::ChordSliceContext;
use harmo::rules::chord::condition::change;
use harmo::rules::chord::condition::stated;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo_bench::manifest::Manifest;
use std::path::Path;

const OP18_4_II: &str = "quartets-beethoven-ludwig-van-op018-no4-2";

/// Line-of-fifths spelling of D♯.
const D_SHARP: i32 = 9;

/// Beethoven, op. 18 no. 4, ii, m. 126: D♯5–F♯4–C4 struck with E3 over the A2 of the downbeat. The diminished
/// seventh vii°7/V sounds whole, so the A–C–E that sounds with it brings no change into play, and its root counts as
/// heard.
#[test]
fn the_diminished_seventh_over_a_is_stated_at_its_first_slice_in_op18_4_ii_m126() {
    assert_eq!(stated_at(OP18_4_II, ("126", 1.5)), Some(true));
}

/// The same figure at m. 122: D♯5–C5–F♯4–E4 over A3.
#[test]
fn the_diminished_seventh_over_a_is_stated_at_its_first_slice_in_op18_4_ii_m122() {
    assert_eq!(stated_at(OP18_4_II, ("122", 1.5)), Some(true));
}

/// Whether D♯ diminished seventh, opening at the slice that begins at `(bar, beat)`, has no change in play there
/// and no identifying member missing; `None` without the corpus.
fn stated_at(id: &str, (bar, beat): (&str, f64)) -> Option<bool> {
    let manifest = Manifest::load(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data")).ok()?;
    let entry = manifest.pieces.iter().find(|piece| piece.id == id)?;
    let score = read_score(&manifest.root.join(&entry.score)).expect("the score reads");
    let bar_start = score.measures.iter().find(|m| m.number == bar).expect("the bar").start;
    let slices = slice_score(&score);
    let at = slice_at(&slices, bar_start + beat - 1.0);
    let context = ChordSliceContext::at(&slices, at, Chord::new(D_SHARP, Quality::DiminishedSeventh), true);
    let change = change::enter(&context);
    Some(change.is_none() && stated::missing(&context, change).is_none())
}

/// The slice that begins at `start`, within a thousandth of a quarter note.
fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice begins there")
}
