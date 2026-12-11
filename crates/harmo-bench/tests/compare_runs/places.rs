use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_bench::compare_runs::frame_effect::Group;
use harmo_bench::compare_runs::places::*;
use harmo_bench::offered::lists::ListRun;
use harmo_bench::offered::lists::Offer;
use harmo_bench::practical::Category;

fn offer(root: i32, whole: Category) -> Offer {
    let label = Label::new(Key::new(0, Mode::Major), None, Chord::new(root, Quality::Major), root);
    Offer { label, verdicts: [whole, Category::Right, Category::Right] }
}

fn run(first: usize, length: usize, offers: &[Offer]) -> ListRun {
    ListRun { first, length, offers: offers.to_vec() }
}

fn right(root: i32) -> Offer {
    offer(root, Category::Right)
}

#[test]
fn frames_offered_the_same_lists_form_no_place() {
    let runs = [run(0, 8, &[right(0)])];
    assert!(compare_piece("p", &runs, &runs).places.is_empty());
}

#[test]
fn a_differing_stretch_inside_longer_runs_is_one_place() {
    let before = [run(0, 16, &[right(0)])];
    let after = [run(0, 4, &[right(0)]), run(4, 8, &[right(1)]), run(12, 4, &[right(0)])];
    let place = &compare_piece("p", &before, &after).places[0];
    assert_eq!((place.first, place.length), (4, 8));
}

#[test]
fn consecutive_runs_with_the_same_lists_join_into_one_place() {
    let before = [run(0, 4, &[right(0)]), run(4, 4, &[right(0)])];
    let after = [run(0, 8, &[right(1)])];
    assert_eq!(compare_piece("p", &before, &after).places.len(), 1);
}

#[test]
fn runs_apart_stay_separate_places() {
    let before = [run(0, 4, &[right(0)]), run(6, 4, &[right(0)])];
    let after = [run(0, 4, &[right(1)]), run(6, 4, &[right(1)])];
    assert_eq!(compare_piece("p", &before, &after).places.len(), 2);
}

#[test]
fn only_frames_both_runs_record_are_paired() {
    let before = [run(0, 8, &[right(0)])];
    let after = [run(4, 8, &[right(0)])];
    assert_eq!(compare_piece("p", &before, &after).paired_frames, 4);
}

#[test]
fn a_place_is_grouped_by_its_effects() {
    let before = [run(0, 4, &[offer(0, Category::Defensible)])];
    let after = [run(0, 4, &[right(1)])];
    assert_eq!(compare_piece("p", &before, &after).places[0].group, Group::Helped);
}
