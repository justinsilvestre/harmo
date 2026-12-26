use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_given;
use harmo::offers::preferred::preferred;
use harmo::offers::preferred::reasons::Because;
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;

type Notes = &'static [(&'static str, i32)];

const TONIC: Notes = &[("C", 48), ("E", 64), ("G", 67), ("C", 72)];
const NEIGHBOR: Notes = &[("C", 48), ("D", 62), ("F", 65), ("B", 71)];
const LEADING: Notes = &[("B", 47), ("D", 62), ("F", 65), ("B", 71)];
const SUBDOMINANT: Notes = &[("F", 53), ("A", 57), ("C", 60), ("F", 65)];
const DOMINANT: Notes = &[("G", 43), ("B", 62), ("D", 67), ("F", 65)];

/// Eighth notes in 4/4, each chord struck.
fn eighths(chords: &[Notes]) -> Vec<Slice> {
    let slice = |(index, notes): (usize, &Notes)| Slice {
        duration: 0.5,
        measure: index / 8,
        metric_level: [4, 1, 2, 1, 3, 1, 2, 1][index % 8],
        ..slice_of(index as f64 / 2.0, notes)
    };
    chords.iter().enumerate().map(slice).collect()
}

/// The readings offered at slice `now`, once the music is over, each with why it is preferred, if it is.
fn offered(slices: &[Slice], now: usize) -> Vec<(String, Option<Because>)> {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(slices, &rules, &config.engine);
    let heard = Heard::through(&analysis, slices, now, slices.len() - 1);
    let pool = OfferPool::for_offers(&heard, &config).expect("readings are offered");
    let given = offered_given(&heard, &pool, &config);
    let named = given.iter().map(|given| format!("{}: {}", given.label().key.name(), given.label().figure()));
    named.zip(preferred(&heard, &given, &config)).collect()
}

fn why(offered: &[(String, Option<Because>)], name: &str) -> Option<Because> {
    offered.iter().find(|(reading, _)| reading == name).unwrap_or_else(|| panic!("{name}: {offered:?}")).1
}

/// Four bars of C major, a chord to each half bar but for the bar given.
fn piece(bar: [Notes; 8]) -> Vec<Slice> {
    let halves = |a: Notes, b: Notes| [a, a, a, a, b, b, b, b];
    let opening = [halves(TONIC, SUBDOMINANT), halves(DOMINANT, TONIC)].concat();
    eighths(&[opening, bar.to_vec(), halves(DOMINANT, TONIC).to_vec()].concat())
}

#[test]
fn the_reading_ranked_first_is_preferred() {
    let offered = offered(&piece([TONIC; 8]), 16);
    assert_eq!(why(&offered, "C: I"), Some(Because::RankedFirst));
}

/// D–F–B over C off the beat decorates C–E–G, which lasts the bar.
#[test]
fn a_chord_off_the_beat_that_decorates_the_bar_s_chord_is_not_ranked_first() {
    let bar = [TONIC, NEIGHBOR, TONIC, TONIC, TONIC, TONIC, TONIC, TONIC];
    assert_eq!(why(&offered(&piece(bar), 17), "C: I"), Some(Because::RankedFirst));
}

/// D–F–B comes in off the beat and V⁷ lasts the bar, so V⁷ fits best, but C–E–G may still go on until the next beat.
#[test]
fn the_chord_of_the_strong_beat_goes_on_under_a_chord_off_the_beat() {
    let bar = [TONIC, NEIGHBOR, DOMINANT, DOMINANT, DOMINANT, DOMINANT, DOMINANT, DOMINANT];
    let offered = offered(&piece(bar), 17);
    assert_eq!(why(&offered, "C: I"), Some(Because::GoesOn { from: 16 }));
}

/// D–F–B over C on the next beat states B–D–F there, so C–E–G no longer goes on.
#[test]
fn the_chord_of_the_strong_beat_ends_where_a_later_beat_states_another() {
    let bar = [TONIC, TONIC, NEIGHBOR, NEIGHBOR, DOMINANT, DOMINANT, DOMINANT, DOMINANT];
    let offered = offered(&piece(bar), 18);
    assert_eq!(why(&offered, "C: I"), None);
}

#[test]
fn the_dominant_seventh_is_preferred_beside_the_leading_tone_chord() {
    let bar = [TONIC, TONIC, LEADING, LEADING, TONIC, TONIC, TONIC, TONIC];
    let offered = offered(&piece(bar), 18);
    assert_eq!(why(&offered, "C: viio"), Some(Because::RankedFirst));
    assert!(matches!(why(&offered, "C: V65"), Some(Because::DominantSeventh { .. })));
}

#[test]
fn the_leading_tone_chord_is_only_possible_beside_the_dominant_seventh() {
    let bar = [TONIC, NEIGHBOR, DOMINANT, DOMINANT, DOMINANT, DOMINANT, DOMINANT, DOMINANT];
    let offered = offered(&piece(bar), 17);
    assert_eq!(why(&offered, "C: V7"), Some(Because::RankedFirst));
    assert_eq!(why(&offered, "C: viio"), None);
}
