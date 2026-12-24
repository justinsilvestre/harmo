use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::compare_runs::frame_effect::*;
use harmo_bench::offered::lists::Offer;
use harmo_bench::practical::Category;

fn offer(root: i32, whole: Category) -> Offer {
    let label = Label::new(Key::new(0, Mode::Major), None, Chord::new(root, Quality::Major), root);
    Offer { label, verdicts: [whole, Category::Right, Category::Right] }
}

const R: Category = Category::Right;
const D: Category = Category::Defensible;
const U: Category = Category::Unexplained;

#[test]
fn a_better_best_verdict_is_a_gain() {
    assert_eq!(effects(&[offer(0, D)], &[offer(1, R)]), [Effect::BestBetter]);
}

#[test]
fn a_doubtful_alternative_added_is_a_loss() {
    assert_eq!(effects(&[offer(0, R)], &[offer(0, R), offer(1, U)]), [Effect::UnexplainedAlternativeAdded]);
}

#[test]
fn an_acceptable_alternative_gained_is_a_gain() {
    assert_eq!(effects(&[offer(0, R)], &[offer(0, R), offer(1, D)]), [Effect::AcceptableAlternativeGained]);
}

#[test]
fn an_acceptable_reading_pushed_behind_a_doubtful_one_breaks_the_order() {
    let effects = effects(&[offer(0, D), offer(1, U)], &[offer(1, U), offer(0, D)]);
    assert!(effects.contains(&Effect::OrderBroken));
}

#[test]
fn an_acceptable_reading_gained_behind_a_doubtful_one_does_not_break_the_order() {
    let effects = effects(&[offer(1, U)], &[offer(1, U), offer(0, D)]);
    assert!(!effects.contains(&Effect::OrderBroken));
}

#[test]
fn a_doubtful_reading_moved_behind_an_acceptable_one_fixes_the_order() {
    let effects = effects(&[offer(1, U), offer(0, D)], &[offer(0, D), offer(1, U)]);
    assert!(effects.contains(&Effect::OrderFixed));
}

#[test]
fn readings_changed_with_the_same_verdicts_have_no_effect() {
    assert_eq!(effects(&[offer(0, R), offer(1, D)], &[offer(0, R), offer(2, D)]), []);
}

#[test]
fn a_frame_with_only_good_effects_is_helped() {
    assert_eq!(Group::of(&[Effect::BestBetter, Effect::OrderFixed]), Group::Helped);
}

#[test]
fn a_frame_with_only_bad_effects_is_hurt() {
    assert_eq!(Group::of(&[Effect::AcceptableAlternativeLost]), Group::Hurt);
}

#[test]
fn a_frame_with_good_and_bad_effects_is_mixed() {
    assert_eq!(Group::of(&[Effect::BestBetter, Effect::UnexplainedAlternativeAdded]), Group::Mixed);
}

#[test]
fn a_frame_without_effects_is_neutral() {
    assert_eq!(Group::of(&[]), Group::Neutral);
}
