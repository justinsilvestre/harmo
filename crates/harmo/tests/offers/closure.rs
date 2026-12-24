//! The cadences that the readings offered hear, which turn on how the music goes on after them.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::closure::hear_offered;
use harmo::pitch::tpc_from_name;
use harmo::readers::cadence::CadenceKind;
use harmo::rules::default_rules;
use harmo::score::slicing::Slice;
use harmo::theory::key::{Key, Mode};

type Notes = Vec<(&'static str, i32)>;

fn tonic() -> Notes {
    vec![("C", 48), ("G", 55), ("E", 64), ("C", 72)]
}

/// Four bars of 4/4, two slices to a quarter note: C major over E for a bar and a half, F major, D minor over F and the
/// dominant for a half note each, and then `last`, an eighth note each.
fn phrase(last: &[Notes]) -> Vec<Slice> {
    let first_inversion = vec![("E", 52), ("G", 55), ("C", 60), ("G", 67)];
    let half_notes: [Notes; 6] = [
        first_inversion.clone(),
        first_inversion.clone(),
        first_inversion,
        vec![("F", 53), ("A", 57), ("C", 60), ("A", 69)],
        vec![("F", 53), ("A", 57), ("D", 62), ("A", 69)],
        vec![("G", 43), ("D", 62), ("G", 67), ("B", 71)],
    ];
    let held = half_notes.iter().flat_map(|notes| (0..4).map(move |eighth| (notes, eighth == 0)));
    let sounding: Vec<(Notes, bool)> = held
        .map(|(notes, struck)| (notes.clone(), struck))
        .chain(last.iter().map(|notes| (notes.clone(), true)))
        .collect();
    let level = |index: usize| match index % 8 {
        0 => 4,
        4 => 3,
        2 | 6 => 2,
        _ => 1,
    };
    let slice = |(index, (notes, struck)): (usize, &(Notes, bool))| {
        let mut slice = slice_of(index as f64 / 2.0, notes);
        slice.notes.iter_mut().for_each(|note| note.attacked = *struck);
        Slice { duration: 0.5, metric_level: level(index), measure: index / 8, ..slice }
    };
    sounding.iter().enumerate().map(slice).collect()
}

/// The cadences in C major that the readings offered at the slice `now` hear there, once the piece is over.
fn cadences_in_c(slices: &[Slice], now: usize) -> Vec<CadenceKind> {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let config = OfferConfig::default();
    let analysis = analyze(slices, &rules, &config.engine);
    let heard = Heard::through(&analysis, slices, now, slices.len() - 1);
    let hearings = hear_offered(std::iter::once(heard), &config).remove(0);
    let cadences = hearings.iter().flat_map(|hearing| hearing.cadences_now());
    let c_major = Key::new(tpc_from_name("C").unwrap(), Mode::Major);
    let mut kinds: Vec<CadenceKind> =
        cadences.filter(|cadence| cadence.key == c_major).map(|c| c.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    kinds
}

const DOMINANT: usize = 20;
const LAST_BAR: usize = 24;

#[test]
fn a_dominant_that_goes_on_to_the_tonic_is_offered_as_no_half_cadence() {
    let slices = phrase(&vec![tonic(); 8]);
    assert_eq!(cadences_in_c(&slices, DOMINANT), []);
    assert_eq!(cadences_in_c(&slices, LAST_BAR), [CadenceKind::Pac]);
}

#[test]
fn a_dominant_that_goes_elsewhere_may_be_offered_as_a_half_cadence() {
    let slices = phrase(&vec![vec![("A", 45), ("C", 60), ("F", 65), ("A", 69)]; 8]);
    assert_eq!(cadences_in_c(&slices, DOMINANT), [CadenceKind::Half]);
}

#[test]
fn a_tonic_broken_from_its_bass_completes_the_cadence() {
    let over_bass = |note| vec![("C", 48), note];
    let broken = [vec![("C", 48)], over_bass(("G", 55)), over_bass(("E", 64)), over_bass(("G", 55))];
    let slices = phrase(&[broken.clone(), broken].concat());
    assert!(!cadences_in_c(&slices, LAST_BAR).is_empty());
}
