use harmo_bench::checks::doubtful_weight;
use harmo_bench::headline::figures::*;
use harmo_bench::layer::judged::LayerAlternatives;
use harmo_bench::offered::counts::ThinCounts;
use harmo_bench::offered::counts::{LayerCounts, OfferedCounts};

#[test]
fn a_saved_piece_without_settled_offers_has_no_best_offered_figure() {
    let piece = PieceCounts {
        practical: None,
        offered: None,
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    assert_eq!(Figure::Best(Layer::Whole).ratios(&piece), None);
}

#[test]
fn the_alternatives_are_shares_of_the_alternatives() {
    let offered = OfferedCounts {
        frames: 4,
        alternatives: LayerCounts { whole: [1, 0, 0, 0, 1], ..LayerCounts::default() },
        ..OfferedCounts::default()
    };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    let ratios = Figure::Alternatives(Layer::Whole).ratios(&piece).unwrap();
    assert_eq!(ratios[0].whole, 2.0);
}

#[test]
fn the_alternatives_per_moment_divide_by_the_moments() {
    let offered = OfferedCounts {
        frames: 4,
        alternatives: LayerCounts { key: [1, 0, 0, 0, 2], ..LayerCounts::default() },
        ..OfferedCounts::default()
    };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    let ratios = Figure::AlternativesPerMoment(Layer::Key).ratios(&piece).unwrap();
    assert_eq!((ratios[4].part, ratios[4].whole, ratios[4].scale), (2.0, 4.0, 1.0));
}

#[test]
fn the_acceptable_share_counts_the_moments_whose_best_offered_is_not_unexplained() {
    let offered = OfferedCounts {
        frames: 4,
        best: LayerCounts { whole: [1, 1, 0, 0, 2], ..LayerCounts::default() },
        thin: Some(Default::default()),
        ..OfferedCounts::default()
    };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    assert_eq!(Figure::Acceptable.ratios(&piece).unwrap()[0].part, 2.0);
}

#[test]
fn the_acceptable_share_leaves_out_the_moments_whose_notes_state_no_chord() {
    let thin =
        ThinCounts { frames: 2, best: LayerCounts { whole: [1, 0, 0, 0, 1], ..LayerCounts::default() } };
    let offered = OfferedCounts {
        frames: 4,
        best: LayerCounts { whole: [1, 1, 0, 0, 2], ..LayerCounts::default() },
        thin: Some(thin),
        ..OfferedCounts::default()
    };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    let ratio = Figure::Acceptable.ratios(&piece).unwrap()[0];
    assert_eq!((ratio.part, ratio.whole), (1.0, 2.0));
}

#[test]
fn the_earned_figure_takes_the_weighted_doubtful_readings_from_the_acceptable_ones() {
    let every = LayerCounts { whole: [1, 1, 1, 0, 1], key: [0, 0, 0, 0, 1], chord: [2, 0, 0, 0, 1] };
    let offered = OfferedCounts { frames: 4, readings: 4, every, ..OfferedCounts::default() };
    let layers = LayerAlternatives { frames: 5, first_key: [4, 0, 0, 0, 0], ..Default::default() };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: Some(&layers),
        order: None,
    };
    let parts: Vec<f64> = Figure::Earned.ratios(&piece).unwrap().iter().map(|r| r.part).collect();
    let [whole, key] = [Layer::Whole, Layer::Key].map(|layer| doubtful_weight(layer).unwrap());
    // No number of acceptable chords makes up for a doubtful one, so only the doubtful one counts.
    assert_eq!(parts, vec![3.0 - whole, -key, -1.0]);
}

#[test]
fn a_saved_run_without_every_reading_offered_has_no_doubtful_figure() {
    let offered = OfferedCounts { frames: 4, readings: 4, ..OfferedCounts::default() };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: None,
        order: None,
    };
    assert_eq!(Figure::DoubtfulPerMoment.ratios(&piece), None);
}

#[test]
fn a_moment_that_offers_nothing_is_left_out_of_the_doubtful_readings_per_moment() {
    let every = LayerCounts { whole: [0, 0, 0, 0, 6], ..LayerCounts::default() };
    let offered = OfferedCounts { frames: 5, readings: 6, every, ..OfferedCounts::default() };
    let layers = LayerAlternatives { frames: 5, first_key: [3, 0, 0, 0, 0], ..Default::default() };
    let piece = PieceCounts {
        practical: None,
        offered: Some(&offered),
        layers: None,
        shared: None,
        layer_alternatives: Some(&layers),
        order: None,
    };
    let ratios = Figure::DoubtfulPerMoment.ratios(&piece).unwrap();
    assert_eq!((ratios[0].part, ratios[0].whole), (6.0, 3.0));
}
