mod still_offered;

use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::judgements::{Found, Judged, Judgement, Judgements, ROUNDS, Subject};
use std::path::PathBuf;

fn judgements() -> Judgements {
    Judgements::read(&PathBuf::from("../..").join(ROUNDS)).unwrap()
}

fn judged(verdicts: &[&str]) -> Judged {
    let judgement =
        |verdict: &&str| Judgement { verdict: verdict.to_string(), reason: String::new(), by: String::new() };
    Judged {
        piece: "piece".into(),
        time: 1.0,
        subject: Subject::Reading,
        named: "A: ii7".into(),
        judgements: verdicts.iter().map(judgement).collect(),
    }
}

fn two_seven_in_a() -> Label {
    let tpc = |name: &str| tpc_from_name(name).unwrap();
    Label::new(Key::new(tpc("A"), Mode::Major), None, Chord::new(tpc("B"), Quality::MinorSeventh), tpc("D"))
}

#[test]
fn every_verdict_of_the_rounds_names_a_place_that_its_round_describes() {
    assert_eq!(judgements().unplaced, Vec::<String>::new());
}

#[test]
fn a_verdict_is_read_with_its_reading_and_reason() {
    let judgements = judgements();
    let of_piece = judgements.of_piece("quartets-beethoven-ludwig-van-op018-no5-4");
    let found = of_piece.iter().find(|judged| judged.time == 638.0 && judged.named == "a: V64/iv").unwrap();
    let first = &found.judgements[0];
    assert!(first.verdict == "wrong" && first.reason.starts_with("C#-E-A over the E pedal"), "{first:?}");
}

#[test]
fn the_verdicts_of_two_judges_on_one_reading_stand_together() {
    let judgements = judgements();
    let of_piece = judgements.of_piece("quartets-beethoven-ludwig-van-op018-no5-4");
    let found = of_piece.iter().find(|judged| judged.time == 638.0 && judged.named == "a: V64/iv").unwrap();
    assert!(found.judgements.len() >= 2);
}

#[test]
fn a_reading_is_wrong_by_some_where_the_judges_part() {
    assert_eq!(judged(&["wrong", "plausible"]).found(), Found::WrongBySome);
}

#[test]
fn a_reading_judged_is_about_that_reading_over_its_own_bass_only() {
    let about = Judged { named: "A: ii65".into(), ..judged(&["wrong"]) };
    assert!(about.is_about(&two_seven_in_a()) && !judged(&["wrong"]).is_about(&two_seven_in_a()));
}

#[test]
fn a_chord_judged_is_about_the_readings_with_it_in_any_key() {
    let about = Judged { subject: Subject::Chord, named: "B mm7 65".into(), ..judged(&["wrong"]) };
    assert!(about.is_about(&two_seven_in_a()));
}

#[test]
fn a_moment_between_two_frames_is_heard_at_the_second() {
    assert_eq!(Judged { time: 1.167, ..judged(&["wrong"]) }.frame(), 10);
}
