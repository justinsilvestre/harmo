use harmo_bench::bootstrap::Interval;
use harmo_bench::bootstrap::offered::*;
use harmo_bench::practical::counts::FrameKinds;
use harmo_bench::practical::counts::PracticalCounts;
use harmo_bench::practical::counts::by_category;
use harmo_bench::practical::{Category, Kind};

/// A piece of ten labelled frames, each offered the given readings, the first reading first.
fn piece(offered: &[Kind]) -> PracticalCounts {
    let mut counts = PracticalCounts::default();
    for _ in 0..10 {
        counts.add_final(FrameKinds { main: offered[0], any: offered[0] }, false);
        counts.add_offered(offered);
    }
    counts
}

fn unexplained(intervals: &[Interval]) -> Interval {
    intervals[Category::Unexplained as usize]
}

#[test]
fn identical_runs_give_no_change_in_alternatives_per_frame() {
    let (now, before) =
        (piece(&[Kind::Exact, Kind::UnexplainedChord]), piece(&[Kind::Exact, Kind::UnexplainedChord]));
    let total = per_frame_changes(&[(&now, &before)], alternative_counts, 1.0)[0];
    assert_eq!((total.change, total.low, total.high), (0.0, 0.0, 0.0));
}

#[test]
fn one_more_unexplained_alternative_at_each_frame_adds_one_per_frame() {
    let (now, before) = (piece(&[Kind::Exact, Kind::UnexplainedChord]), piece(&[Kind::Exact]));
    let changes = per_frame_changes(&[(&now, &before)], alternative_counts, 1.0);
    assert_eq!(unexplained(&changes[1..]).change, 1.0);
}

#[test]
fn a_better_offered_reading_raises_the_best_offered_share_of_right() {
    let (now, before) = (piece(&[Kind::UnexplainedChord, Kind::Exact]), piece(&[Kind::UnexplainedChord]));
    let changes = per_frame_changes(&[(&now, &before)], |c| by_category(&c.offered_best).to_vec(), 100.0);
    assert_eq!(changes[Category::Right as usize].change, 100.0);
}

#[test]
fn the_share_of_the_alternatives_is_a_ratio_of_alternatives() {
    let now = piece(&[Kind::Exact, Kind::UnexplainedChord, Kind::ChordBass]);
    let before = piece(&[Kind::Exact, Kind::UnexplainedChord]);
    assert_eq!(unexplained(&alternative_share_changes(&[(&now, &before)])).change, -50.0);
}

#[test]
fn a_second_reading_at_each_frame_adds_one_reading_per_frame() {
    let (now, before) = (piece(&[Kind::Exact, Kind::Exact]), piece(&[Kind::Exact]));
    let readings = per_frame_changes(&[(&now, &before)], |c| vec![c.offered_readings], 1.0);
    assert_eq!(readings[0].change, 1.0);
}
