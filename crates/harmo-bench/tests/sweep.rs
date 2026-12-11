use harmo_bench::sweep::*;
use std::collections::BTreeMap;

fn spec(one_at_a_time: bool) -> SweepSpec {
    let grid = BTreeMap::from([("a".to_string(), vec![1.0, 2.0]), ("b".to_string(), vec![3.0, 4.0, 5.0])]);
    SweepSpec {
        sets: vec![],
        objective_set: "all".into(),
        objective: "acceptable offered".into(),
        base: BTreeMap::new(),
        grid,
        one_at_a_time,
    }
}

#[test]
fn grid_tries_every_combination() {
    assert_eq!(settings(&spec(false)).len(), 6);
}

#[test]
fn one_at_a_time_includes_the_base() {
    assert_eq!(settings(&spec(true)).len(), 6);
}
