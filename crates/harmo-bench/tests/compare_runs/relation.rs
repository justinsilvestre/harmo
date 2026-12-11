use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::compare_runs::relation::*;
use harmo_bench::offered::lists::Offer;
use harmo_bench::practical::Category;

fn offer(key: Key, root: i32) -> Offer {
    let label = Label::new(key, None, Chord::new(root, Quality::Major), root);
    Offer { label, verdicts: [Category::Right; 3] }
}

const C: Key = Key { tonic: 0, mode: Mode::Major };
const A_MINOR: Key = Key { tonic: 3, mode: Mode::Minor };

#[test]
fn an_alternative_added_is_named_against_the_first_reading() {
    let kinds = kinds_of_difference(&[offer(C, 0)], &[offer(C, 0), offer(A_MINOR, 0)]);
    assert_eq!(kinds, ["key: relative"]);
}

#[test]
fn a_new_first_reading_is_named_against_the_old_one() {
    assert_eq!(kinds_of_difference(&[offer(C, 0)], &[offer(C, 1)]), ["chord: another root"]);
}

#[test]
fn the_same_readings_in_another_order_are_reordered() {
    let (a, b) = (offer(C, 0), offer(C, 1));
    assert_eq!(kinds_of_difference(&[a, b], &[b, a]), ["same readings, reordered"]);
}
