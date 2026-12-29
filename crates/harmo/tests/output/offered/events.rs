use harmo::output::analysis::Status;
use harmo::output::offered::events::*;
use harmo::output::offered::moments::HeardThere;
use harmo::output::offered::moments::OfferedMoment;
use harmo::output::phrases::PlaceOutput;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

fn hearer(rank: usize) -> OfferedHearer {
    OfferedHearer { rank, shares_rank: false, key: "C".into(), figure: "I".into() }
}

fn tonic() -> Label {
    let key = Key::parse("C", "major").unwrap();
    Label::new(key, None, Chord::new(key.tonic, Quality::Major), key.tonic)
}

fn place(slice: usize) -> PlaceOutput {
    PlaceOutput { slice, time: slice as f64, measure: "1".into() }
}

/// A moment at slice `at` whose offered readings end a phrase there or not, judged three slices later.
fn moment(at: usize, endings: &[bool]) -> OfferedMoment {
    let readings = endings
        .iter()
        .enumerate()
        .map(|(index, &ends_phrase)| HeardThere {
            hearer: hearer(index + 1),
            label: tonic(),
            cadences: vec![],
            ends_phrase,
            key_changes: vec![],
            tonicizations: vec![],
        })
        .collect();
    OfferedMoment { at: place(at), heard: place(at + 3), readings }
}

fn endings(moments: &[OfferedMoment], top: &[usize]) -> Vec<OfferedEvent<usize>> {
    let events_of = |moment: &OfferedMoment, reading: &HeardThere| {
        if reading.ends_phrase { vec![moment.at.slice] } else { vec![] }
    };
    offered_events(moments, events_of, |slice| top.contains(slice), |a, b| a == b)
}

#[test]
fn an_event_heard_by_two_readings_is_listed_once() {
    let listed = endings(&[moment(5, &[true, true])], &[]);
    assert_eq!(listed[0].heard_by, vec![hearer(1), hearer(2)]);
}

#[test]
fn an_event_of_the_reading_ranked_first_at_the_end_is_marked() {
    assert!(endings(&[moment(5, &[false, true])], &[5])[0].in_top);
}

#[test]
fn an_event_heard_at_two_moments_is_listed_twice() {
    assert_eq!(endings(&[moment(5, &[true]), moment(5, &[true])], &[]).len(), 2);
}

#[test]
fn an_event_is_known_after_the_slice_its_readings_are_judged_at() {
    let listed = endings(&[moment(2, &[false]), moment(5, &[false, true])], &[]);
    assert_eq!(listed[0].heard.slice, 8);
}

#[test]
fn an_event_that_every_reading_offered_hears_is_determined() {
    assert_eq!(endings(&[moment(5, &[true, true])], &[])[0].status, Status::Determined);
}

#[test]
fn an_event_that_some_reading_offered_does_not_hear_is_interpretive() {
    assert_eq!(endings(&[moment(5, &[false, true])], &[])[0].status, Status::Interpretive);
}
