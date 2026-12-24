use harmo::engine::bass::Bass;
use harmo::engine::model::{ChordSegment, Function, KeyHypothesisId, KeySegment};
use harmo::offers::offered::closure::{OfferedCadence, OfferedHearing};
use harmo::readers::cadence::judgment::{Judgment, Role};
use harmo::readers::cadence::{Cadence, CadenceKind};
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::cadence::labels::CadenceLabels;
use harmo_bench::cadence::labels::{CadenceLabel, CadenceSource};
use harmo_bench::cadence::offered::*;

fn slices(count: usize) -> Vec<Slice> {
    let slice = |at: usize| Slice {
        start: at as f64 * 4.0,
        duration: 4.0,
        notes: vec![],
        measure: at,
        metric_level: 4,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    (0..count).map(slice).collect()
}

fn hearing(cadence: Option<(usize, CadenceKind)>, ends_phrase: bool) -> OfferedHearing {
    let key = Key::new(0, Mode::Major);
    let label = Label::new(key, None, Chord::new(0, Quality::Major), 0);
    let heard = |slice: usize| {
        let (function, start) = (Function::diatonic(key), slice as u32);
        let chord = ChordSegment {
            chord: label.chord(),
            start,
            duration: 4.0,
            members_heard: 0,
            bass: Bass::default(),
            held_bass: None,
            listening: Default::default(),
        };
        KeySegment { heard: chord, function }
    };
    let judged = |(slice, kind)| OfferedCadence {
        cadence: Cadence { slice, kind, key },
        judgment: Judgment::new(kind, key, &[(Role::Arrival, Some(&heard(slice)))]),
    };
    let cadences = cadence.map(judged).into_iter().collect();
    OfferedHearing { hypothesis: KeyHypothesisId::new(0), label, cadences, ends_phrase }
}

fn labels(cadences: &[(f64, CadenceKind)]) -> CadenceLabels {
    let label = |&(time, kind): &(f64, CadenceKind)| CadenceLabel { time, kind: Some(kind), key: None };
    CadenceLabels { source: CadenceSource::Dcml, labels: cadences.iter().map(label).collect() }
}

/// Counts four moments a bar apart, with a PAC labeled at the third.
fn counted(hearings: &[Vec<OfferedHearing>]) -> OfferedClosure {
    count_offered(hearings, &slices(4), Some(&labels(&[(8.0, CadenceKind::Pac)])), Some(&[8.0]))
}

#[test]
fn a_label_is_offered_when_an_alternative_hears_its_cadence() {
    let at_label =
        vec![hearing(Some((2, CadenceKind::Iac)), false), hearing(Some((2, CadenceKind::Pac)), false)];
    let closure = counted(&[vec![], vec![], at_label, vec![]]);
    assert_eq!(closure.by_type[CadenceKind::Pac as usize].labels_offered, 1);
}

#[test]
fn a_cadence_of_another_type_than_the_label_is_unexplained_for_its_type() {
    let at_label = vec![hearing(Some((2, CadenceKind::Iac)), false)];
    let closure = counted(&[vec![], vec![], at_label, vec![]]);
    assert_eq!(closure.by_type[CadenceKind::Iac as usize].unexplained, 1);
}

#[test]
fn a_cadence_of_another_type_than_the_label_is_explained_as_a_cadence_of_any_type() {
    let at_label = vec![hearing(Some((2, CadenceKind::Iac)), false)];
    let closure = counted(&[vec![], vec![], at_label, vec![]]);
    assert_eq!(closure.any.unexplained, 0);
}

#[test]
fn a_cadence_far_from_every_label_is_unexplained() {
    let closure = counted(&[vec![hearing(Some((0, CadenceKind::Pac)), false)], vec![], vec![], vec![]]);
    assert_eq!(closure.any.unexplained, 1);
}

#[test]
fn readings_that_hear_the_same_cadence_offer_it_once() {
    let same = vec![hearing(Some((2, CadenceKind::Pac)), false), hearing(Some((2, CadenceKind::Pac)), false)];
    assert_eq!(counted(&[vec![], vec![], same, vec![]]).any.offered, 1);
}

#[test]
fn an_unexplained_cadence_ahead_of_the_labeled_one_is_out_of_order() {
    let at_label =
        vec![hearing(Some((2, CadenceKind::Iac)), false), hearing(Some((2, CadenceKind::Pac)), false)];
    let order = counted(&[vec![], vec![], at_label, vec![]]).order;
    assert_eq!((order.moments, order.out_of_order), (1, 1));
}

#[test]
fn no_cadence_ahead_of_the_labeled_one_keeps_the_order() {
    let at_label = vec![hearing(None, false), hearing(Some((2, CadenceKind::Pac)), false)];
    assert_eq!(counted(&[vec![], vec![], at_label, vec![]]).order.out_of_order, 0);
}

#[test]
fn a_phrase_ending_that_an_alternative_hears_offers_the_label() {
    let at_label = vec![hearing(None, false), hearing(None, true)];
    let phrases = counted(&[vec![], vec![], at_label, vec![]]).phrases.unwrap();
    assert_eq!((phrases.labels_offered, phrases.offered), (1, 1));
}
