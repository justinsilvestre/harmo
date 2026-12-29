use super::{doubtful_reading, label};
use harmo::offers::offer::{COMMON_CHORD_BEFORE_SIGN, LEADS_TO_DOMINANT};
use harmo::theory::chord::Quality;
use harmo_bench::doubtful::Told;
use harmo_bench::doubtful::faults::{chord_fault, key_fault};
use harmo_bench::doubtful::key_origin::Role;
use harmo_bench::doubtful::notes::HeardIn;

/// A reading in G where the expert is in C.
fn in_g(change: impl Fn(&mut Told)) -> Told {
    let mut told = doubtful_reading();
    told.reading = label("G", "D", Quality::Major);
    told.key.experts_left = None;
    change(&mut told);
    told
}

fn with_chord(change: impl Fn(&mut Told)) -> Told {
    let mut told = doubtful_reading();
    change(&mut told);
    told
}

#[test]
fn a_key_that_the_expert_heard_since_it_came_in_is_an_old_key() {
    let told = in_g(|told| told.key.experts_left = Some(4.0));
    assert_eq!(key_fault(&told).name, "an old key is kept");
}

#[test]
fn a_key_that_the_expert_heard_only_before_it_came_in_is_no_old_key() {
    let told = in_g(|told| told.key.experts_left = Some(12.0));
    assert_eq!(key_fault(&told).name, "the key held is one that no expert has heard since it came in");
}

#[test]
fn a_local_tonic_that_no_expert_hears_is_a_new_key() {
    let told = in_g(|told| told.key.role = Role::Local);
    assert_eq!(key_fault(&told).name, "a new key is let in that no expert hears there");
}

#[test]
fn a_common_chord_is_told_by_whether_its_other_key_is_offered_soon() {
    let told = in_g(|told| told.rules.offered = COMMON_CHORD_BEFORE_SIGN);
    assert_eq!(key_fault(&told).case, "that key is not offered within two bars");
}

#[test]
fn a_chord_that_leads_to_a_dominant_is_named_in_a_key_to_come() {
    let told = in_g(|told| told.rules.offered = LEADS_TO_DOMINANT);
    assert_eq!(key_fault(&told).name, "its chord is named in a key to come");
}

#[test]
fn a_key_on_the_experts_tonic_is_in_its_other_mode() {
    let told = in_g(|told| told.reading = label("c", "G", Quality::Major));
    assert_eq!(key_fault(&told).name, "it is in the other mode of the expert's key");
}

#[test]
fn a_chord_gathered_from_its_span_never_sounds_whole() {
    let told = with_chord(|told| {
        told.chord.heard_in = HeardIn::Span;
        told.chord.sounds_whole = false;
        told.chord.acceptable_before = true;
    });
    assert_eq!(chord_fault(&told).name, "its chord never sounds whole");
}

#[test]
fn a_chord_acceptable_earlier_in_its_span_goes_on_too_long() {
    let told = with_chord(|told| told.chord.acceptable_before = true);
    assert_eq!(chord_fault(&told).name, "its chord goes on after it has ended");
}

#[test]
fn a_note_outside_the_chord_is_told_by_its_beat() {
    let told = with_chord(|told| {
        told.chord.another_holds_more = true;
        told.chord.outside_level = 1;
    });
    assert_eq!(chord_fault(&told).case, "struck off the beat");
}

#[test]
fn a_triad_beside_its_seventh_chord_is_a_seventh_apart() {
    let told = with_chord(|told| told.reading = label("C", "C", Quality::MajorSeventh));
    assert_eq!(chord_fault(&told).name, "a seventh is added or left out");
}
