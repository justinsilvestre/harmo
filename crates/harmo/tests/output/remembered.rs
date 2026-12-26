use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::Overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::engine::test_layers::slice_of;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::told::ToldHistory;
use harmo::output::remembered::*;
use harmo::rules::default_rules;

const C: [(&str, i32); 4] = [("C", 48), ("E", 64), ("G", 67), ("C", 72)];
const G7: [(&str, i32); 4] = [("G", 43), ("B", 62), ("F", 65), ("D", 74)];
const F: [(&str, i32); 4] = [("F", 41), ("A", 60), ("C", 65), ("F", 77)];

fn told(heard: &Heard, hypothesis: KeyHypothesisId) -> Option<RememberedOutput> {
    remembered_output(heard, &ToldHistory::of(heard, &[hypothesis]))
}

/// What the reading held at the end remembers as its last chord arrives.
fn remembered_at_last(chords: &[&[(&str, i32)]]) -> Option<RememberedOutput> {
    let slices: Vec<_> = chords.iter().enumerate().map(|(i, chord)| slice_of(i as f64, chord)).collect();
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
    let heard = Heard::at(&analysis, &slices, slices.len() - 1, 0.0);
    told(&heard, heard.held_reading().last()?.hypothesis)
}

/// What each reading held at the end remembers as its last chord arrives.
fn remembered_by_all(chords: &[&[(&str, i32)]]) -> Vec<RememberedOutput> {
    let slices: Vec<_> = chords.iter().enumerate().map(|(i, chord)| slice_of(i as f64, chord)).collect();
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &OfferConfig::default().engine);
    let heard = Heard::at(&analysis, &slices, slices.len() - 1, 0.0);
    let held = heard.beam(slices.len() - 1).unwrap();
    let remembered = |hypothesis| told(&heard, hypothesis);
    held.iter().filter_map(remembered).collect()
}

#[test]
fn names_the_dominant_whose_goal_is_awaited_with_its_numeral_and_where_it_began() {
    let awaited: Vec<_> = remembered_by_all(&[&C, &G7, &C]).into_iter().filter_map(|r| r.awaited).collect();
    let expected =
        AwaitedOutput { at: 1.0, figure: "V7".into(), key: "C".into(), goal: "C".into(), applied: false };
    assert!(awaited.contains(&expected), "{awaited:?}");
}

#[test]
fn names_no_dominant_after_a_chord_that_points_nowhere() {
    let awaited = remembered_at_last(&[&C, &F, &C]).and_then(|remembered| remembered.awaited);
    assert_eq!(awaited, None);
}

#[test]
fn names_the_keys_the_opening_is_still_open_between() {
    let remembered = remembered_by_all(&[&C, &F, &C]);
    let open =
        |r: &RememberedOutput| r.opening_keys.contains(&"C".into()) && r.opening_keys.contains(&"F".into());
    assert!(remembered.iter().all(open), "{remembered:?}");
}

#[test]
fn names_one_opening_key_once_the_opening_has_settled() {
    let remembered = remembered_by_all(&[&C, &G7, &C, &F, &C]);
    assert!(remembered.iter().all(|r| r.opening_keys == ["C"]), "{remembered:?}");
}

/// The search stores one history for each state, the first proposed, which decides nothing: what is told is the history whose
/// keys best account for the music.
#[test]
fn tells_no_other_key_before_one_that_every_chord_heard_belongs_to() {
    let remembered = remembered_by_all(&[&C, &F, &G7, &C, &F, &C]);
    let in_c: Vec<_> = remembered.iter().filter(|r| r.key == "C").collect();
    assert!(!in_c.is_empty());
    assert!(in_c.iter().all(|r| r.before.is_none() && r.since == 0.0), "{in_c:?}");
}
