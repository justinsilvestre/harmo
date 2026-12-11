use harmo::output::cadences::alternatives::*;

fn reading(kind: &'static str, key: &str) -> Option<CadenceReading> {
    Some(CadenceReading { kind, key: key.into() })
}

fn implied() -> Vec<Ranked> {
    vec![
        Ranked::implied(reading("PAC", "C"), 0.0, vec![]),
        Ranked::implied(reading("HC", "G"), 0.6, vec![]),
        Ranked::implied(None, 0.9, vec![]),
        Ranked::implied(reading("HC", "G"), 1.2, vec![]),
        Ranked::implied(reading("PAC", "C"), 1.5, vec![]),
        Ranked::implied(reading("IAC", "C"), 2.0, vec![]),
    ]
}

#[test]
fn the_held_reading_takes_the_gap_of_its_best_hypothesis() {
    assert_eq!(rank_alternatives(&implied(), reading("PAC", "C"), 4).own_gap, Some(0.0));
}

#[test]
fn alternatives_are_listed_once_at_their_smallest_gap_smallest_first() {
    let gaps: Vec<f32> = rank_alternatives(&implied(), reading("PAC", "C"), 4)
        .alternatives
        .iter()
        .map(|r| r.score_gap)
        .collect();
    assert_eq!(gaps, vec![0.6, 0.9, 2.0]);
}

#[test]
fn no_cadence_is_an_alternative_like_any_other() {
    let ranking = rank_alternatives(&implied(), reading("PAC", "C"), 4);
    assert_eq!(ranking.alternatives[1].cadence, None);
}

#[test]
fn the_count_includes_the_held_reading() {
    assert_eq!(rank_alternatives(&implied(), reading("PAC", "C"), 2).alternatives.len(), 1);
}

#[test]
fn a_held_reading_that_no_hypothesis_implies_has_no_gap() {
    assert_eq!(rank_alternatives(&implied(), reading("DC", "C"), 4).own_gap, None);
}

#[test]
fn gaps_given_out_of_order_are_ranked_smallest_first() {
    let implied = vec![Ranked::implied(None, 0.8, vec![]), Ranked::implied(reading("HC", "G"), 0.3, vec![])];
    assert_eq!(
        rank_alternatives(&implied, reading("PAC", "C"), 4).alternatives[0].cadence,
        reading("HC", "G")
    );
}

#[test]
fn readings_within_the_held_reading_come_first() {
    let within =
        Ranked { time: Some(3.0), within_reading: true, ..Ranked::implied(reading("HC", "C"), 0.0, vec![]) };
    let ranking = with_readings_within(rank_alternatives(&implied(), reading("PAC", "C"), 4), vec![within]);
    assert!(ranking.alternatives[0].within_reading);
}
