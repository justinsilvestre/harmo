use harmo::output::cadences::alternatives::*;

fn reading(kind: &'static str, key: &str) -> Option<CadenceReading> {
    Some(CadenceReading { kind, key: key.into() })
}

fn implied() -> Vec<Ranked> {
    vec![
        Ranked::implied(reading("PAC", "C"), vec![]),
        Ranked::implied(reading("HC", "G"), vec![]),
        Ranked::implied(None, vec![]),
        Ranked::implied(reading("HC", "G"), vec![]),
        Ranked::implied(reading("PAC", "C"), vec![]),
        Ranked::implied(reading("IAC", "C"), vec![]),
    ]
}

#[test]
fn alternatives_are_listed_once_in_the_order_of_their_first_hypothesis_without_the_held_reading() {
    let cadences: Vec<_> =
        rank_alternatives(&implied(), reading("PAC", "C")).into_iter().map(|r| r.cadence).collect();
    assert_eq!(cadences, vec![reading("HC", "G"), None, reading("IAC", "C")]);
}

#[test]
fn a_held_reading_that_no_hypothesis_implies_leaves_every_reading_an_alternative() {
    assert_eq!(rank_alternatives(&implied(), reading("DC", "C")).len(), 4);
}
