use harmo_bench::judged_offers::JudgedOffers;
use harmo_bench::layer::judged::LayerAlternatives;
use harmo_bench::offered::counts::{LayerCounts, OfferedCounts};
use harmo_bench::offered::lists::OfferedLists;
use harmo_bench::offered::shared_moments::{Shared, SharedMoments, Tally};

/// The offers of a piece, each run of frames naming the reading `0` by its verdicts, the same on every layer. `every`
/// is their sum by verdict.
fn whole(runs: &[&str], every: [u64; 5]) -> JudgedOffers {
    JudgedOffers {
        counts: OfferedCounts {
            readings: every.iter().sum(),
            every: LayerCounts { whole: every, key: every, chord: every },
            ..Default::default()
        },
        lists: OfferedLists {
            readings: vec!["C: I|- C M 0".to_string()],
            runs: runs.iter().map(|run| run.to_string()).collect(),
            ..Default::default()
        },
        ..Default::default()
    }
}

fn by_layer(moments: &[&str]) -> JudgedOffers {
    let moments = moments.iter().map(|text| text.to_string()).collect();
    JudgedOffers {
        layers: LayerAlternatives { frames: 4, moments, ..Default::default() },
        ..Default::default()
    }
}

fn tally(acceptable: u64, doubtful: u64) -> Tally {
    Tally { acceptable, doubtful }
}

#[test]
fn a_moment_where_one_run_offers_nothing_is_left_out() {
    let before = whole(&["0+2 0uuu", "2+2 -"], [0, 0, 0, 0, 2]);
    let after = whole(&["0+4 0uuu"], [0, 0, 0, 0, 4]);
    let shared = SharedMoments::of(&after, &before).whole.unwrap();
    assert_eq!((shared.moments, shared.after[0], shared.before[0]), (2, tally(0, 2), tally(0, 2)));
}

#[test]
fn readings_lost_at_a_moment_do_not_lower_the_doubtful_ones_compared() {
    let before = whole(&["0+4 0uuu"], [0, 0, 0, 0, 4]);
    let after = whole(&["0+1 0uuu", "1+3 -"], [0, 0, 0, 0, 1]);
    let shared = SharedMoments::of(&after, &before).whole.unwrap();
    assert_eq!((shared.after[0].doubtful, shared.before[0].doubtful), (1, 1));
}

#[test]
fn runs_of_frames_that_overlap_are_compared_frame_by_frame() {
    let before = whole(&["0+3 0rrr", "3+3 0uuu"], [3, 0, 0, 0, 3]);
    let after = whole(&["0+1 0uuu", "1+5 0rrr"], [5, 0, 0, 0, 1]);
    let shared = SharedMoments::of(&after, &before).whole.unwrap();
    assert_eq!((shared.moments, shared.after[0], shared.before[0]), (6, tally(5, 1), tally(3, 3)));
}

#[test]
fn lists_that_do_not_add_up_to_the_counts_are_not_compared() {
    let after = whole(&["0+4 0uuu"], [0, 0, 0, 0, 4]);
    let before = whole(&["0+4 0uuu"], [0, 0, 0, 0, 8]);
    assert_eq!(SharedMoments::of(&after, &before).whole, None);
}

#[test]
fn the_keys_and_chords_offered_by_layer_are_compared_where_both_runs_offer_them() {
    let (after, before) = (by_layer(&["0+4 ru du"]), by_layer(&["0+1 r uu", "1+3 - -"]));
    let expected =
        Shared { moments: 1, after: [tally(1, 1), tally(1, 1)], before: [tally(1, 0), tally(0, 2)] };
    assert_eq!(SharedMoments::of(&after, &before).layers, Some(expected));
}

#[test]
fn a_run_without_the_offers_by_layer_at_each_moment_is_not_compared() {
    assert_eq!(SharedMoments::of(&by_layer(&["0+4 ru du"]), &by_layer(&[])).layers, None);
}
