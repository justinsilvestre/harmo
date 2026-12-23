use harmo_bench::judged_offers::JudgedOffers;
use harmo_bench::judging_point::JudgingPoint::{self, End, TwoBars};
use harmo_bench::report::RunRecord;
use harmo_bench::report::one_point::sort_by_point;
use serde_json::{Value, json};

/// A run as the bench saved it when it judged at one point only, `settled_lag` quarter notes after each moment.
fn earlier_run(settled_lag: f64) -> RunRecord {
    let judged = JudgedOffers::default();
    let counts = serde_json::to_value(&judged.counts).unwrap();
    let mut run = json!({
        "label": "before", "timestamp": 0, "seconds": 0.0, "settings": {"settled_lag": settled_lag},
        "sets": [{"name": "tune", "pieces": 1, "frames": 8, "offered": counts.clone(), "agreement": null}],
        "pieces": [{"id": "a", "frames": 8, "seconds": 0.0, "offered": counts, "offered_lists": judged.lists,
            "layer_alternatives": judged.layers}],
    });
    sort_by_point(&mut run);
    serde_json::from_value(run).unwrap()
}

fn points_held(run: &RunRecord) -> Vec<JudgingPoint> {
    JudgingPoint::ALL.into_iter().filter(|&point| run.is_judged_at(point)).collect()
}

#[test]
fn a_run_judged_two_bars_on_holds_only_the_second_check() {
    assert_eq!(points_held(&earlier_run(8.0)), vec![TwoBars]);
}

#[test]
fn a_run_judged_past_every_end_holds_only_the_figures_of_the_end() {
    assert_eq!(points_held(&earlier_run(100000.0)), vec![End]);
}

#[test]
fn a_set_keeps_its_figures_at_the_same_point() {
    let run = earlier_run(8.0);
    assert!(run.sets[0].judged.two_bars.is_some() && run.sets[0].judged.at_end.is_none());
}

#[test]
fn a_run_says_why_it_cannot_be_compared_at_a_point_it_lacks() {
    let why = earlier_run(8.0).why_not_judged_at(End).unwrap();
    assert!(
        why.ends_with("8 quarter notes after each moment, so it holds none judged at the end of the piece")
    );
}

#[test]
fn a_run_with_both_points_is_left_as_it_is() {
    let run = json!({"settings": {"settled_lag": 8.0}, "pieces": [{"id": "a", "judged": {"at_end": null}}]});
    let mut sorted: Value = run.clone();
    sort_by_point(&mut sorted);
    assert_eq!(sorted, run);
}
