use super::doubtful_reading;
use harmo_bench::doubtful::Told;
use harmo_bench::doubtful::causes::Cause;
use harmo_bench::doubtful::tally::Tally;
use harmo_bench::judgements::{Judged, Judgement, Subject};
use harmo_bench::practical::Category;

const KEY: Cause = Cause { name: "key", case: "one" };
const CHORD: Cause = Cause { name: "chord", case: "" };

fn told(key_cause: Option<Cause>, chord_cause: Option<Cause>) -> Told {
    Told { key_cause, chord_cause, ..doubtful_reading() }
}

fn acceptable() -> Told {
    Told { verdicts: [Category::Right; 3], ..doubtful_reading() }
}

fn judged(verdicts: &[&str]) -> Option<Judged> {
    let judgement =
        |verdict: &&str| Judgement { verdict: verdict.to_string(), reason: String::new(), by: String::new() };
    Some(Judged {
        piece: "piece".into(),
        time: 0.0,
        subject: Subject::Reading,
        named: "C: ii".into(),
        judgements: verdicts.iter().map(judgement).collect(),
    })
}

#[test]
fn a_reading_doubtful_in_key_and_chord_is_counted_under_both() {
    let tally = Tally::of("piece", 8, &[told(Some(KEY), Some(CHORD))]);
    let faults: Vec<(&str, usize)> =
        tally.faults().iter().map(|(name, count)| (*name, count.doubtful)).collect();
    assert_eq!(faults, [("chord", 8), ("key", 8)]);
}

#[test]
fn only_a_reading_with_one_fault_counts_as_doubtful_for_it_alone() {
    let tally = Tally::of("piece", 8, &[told(Some(KEY), Some(CHORD)), told(Some(KEY), None)]);
    assert_eq!(tally.faults()[0].1.alone, 8);
}

#[test]
fn a_rule_counts_the_acceptable_readings_that_it_lets_in() {
    let tally = Tally::of("piece", 8, &[told(None, Some(CHORD)), acceptable()]);
    let (rule, count) = tally.rules_of(1)[0];
    assert_eq!((rule, count.doubtful, count.acceptable, count.only_acceptable), ("key.held", 8, 8, 8));
}

#[test]
fn a_reading_counts_as_wrong_where_every_judge_called_it_so() {
    let split = Told { judged: judged(&["wrong", "plausible"]), ..told(None, Some(CHORD)) };
    let wrong = Told { judged: judged(&["wrong", "wrong"]), ..told(None, Some(CHORD)) };
    let tally = Tally::of("piece", 8, &[split, wrong]);
    assert_eq!((tally.all.judged, tally.all.wrong), (2, 1));
}

#[test]
fn merged_tallies_put_the_readings_called_wrong_first_among_the_examples() {
    let long = Told { frames: 64, ..told(None, Some(CHORD)) };
    let wrong = Told { judged: judged(&["wrong"]), ..told(None, Some(CHORD)) };
    let merged = Tally::of("long", 64, &[long]).merge(Tally::of("wrong", 8, &[wrong]));
    let pieces: Vec<&str> = merged.examples["chord"].iter().map(|example| example.piece.as_str()).collect();
    assert_eq!(pieces, ["wrong", "long"]);
}
