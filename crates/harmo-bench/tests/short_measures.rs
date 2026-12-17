//! How the score's time and metre are reckoned (`Config::reckoning`), checked on the real places where they decide
//! what the search that holds a listener state offers: a closing short measure that completes the opening pickup
//! begins on a downbeat (`ShortMeasures::Paired`), and a resolution exactly two quarter notes after a slice falls
//! within the look-ahead (`Reckoning::grid_times`).
//!
//! They are slow, so they run only with `HARMO_EVIDENCE_TESTS` set:
//! `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests short_measures`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::score::meter::ShortMeasures;
use harmo::score::slicing::{Reckoning, slice_score_with};

const BOTH: Reckoning = Reckoning { short_measures: ShortMeasures::Paired, grid_times: true };

/// A reading offered at a downbeat: the piece, the measure, the key's name and the figure.
struct Place {
    piece: &'static str,
    measure: &'static str,
    key: &'static str,
    figure: &'static str,
}

#[test]
fn the_tonic_arrives_on_the_downbeat_of_the_closing_measure_of_k279_ii() {
    let place =
        Place { piece: "piano-sonatas-mozart-wolfgang-amadeus-k279-2", measure: "74", key: "F", figure: "I" };
    assert_offered(&place, BOTH);
}

#[test]
fn the_cadence_before_a_repeat_confirms_d_in_chorale_086() {
    let place = Place {
        piece: "early-choral-bach-johann-sebastian-chorales-086",
        measure: "9",
        key: "D",
        figure: "V",
    };
    assert_offered(&place, BOTH);
}

#[test]
fn a_variation_ends_on_the_downbeat_of_the_measure_before_its_repeat_in_op_18_no_4_iv() {
    let place =
        Place { piece: "quartets-beethoven-ludwig-van-op018-no4-4", measure: "24", key: "Ab", figure: "I" };
    assert_offered(&place, BOTH);
}

/// Checks that the search that holds a listener state, on the score sliced as `reckoning` says, offers the place's
/// reading at the downbeat of its measure.
fn assert_offered(place: &Place, reckoning: Reckoning) {
    let Some(manifest) = corpus_manifest().filter(|_| is_evidence_run(place.piece)) else { return };
    let score = read_piece(&manifest, place.piece);
    let slices = slice_score_with(&score, reckoning);
    let measure =
        score.measures.iter().position(|m| m.number == place.measure).expect("the measure is there");
    let at = slices.iter().position(|s| s.measure == measure).expect("the measure sounds");
    let (rules, config) = listener_states_setup();
    let analysis = analyze(&slices, &rules, &config.engine);
    let offered: Vec<String> = offered_at(&analysis, &slices, at, &config)
        .into_iter()
        .map(|label| format!("{} in {}", label.figure(), label.key.name()))
        .collect();
    let wanted = format!("{} in {}", place.figure, place.key);
    assert!(
        offered.contains(&wanted),
        "{} m. {}: {wanted} not offered among {offered:?}",
        place.piece,
        place.measure
    );
}
