use harmo_bench::compare_runs::Comparison;
use harmo_bench::compare_runs::frame_effect::Group;
use harmo_bench::compare_runs::places::Place;
use harmo_bench::compare_runs::summary::*;
use std::collections::HashMap;

fn place(piece: &str, length: usize, group: Group) -> Place {
    let kinds = vec!["key: relative".to_string()];
    Place {
        piece: piece.into(),
        first: 0,
        length,
        before: vec![],
        after: vec![],
        effects: vec![],
        group,
        kinds,
    }
}

fn comparison() -> Comparison {
    let places = vec![place("a", 4, Group::Helped), place("b", 8, Group::Hurt), place("a", 2, Group::Helped)];
    let paired_frames = [("a".to_string(), 100), ("b".to_string(), 100)].into();
    Comparison { places, paired_frames, unpaired_pieces: 0 }
}

#[test]
fn the_frames_of_each_group_are_summed() {
    assert_eq!(summarize(&comparison(), &[], &HashMap::new()).all.frames, [6, 8, 0, 0]);
}

#[test]
fn a_set_counts_only_its_own_pieces() {
    let sets_of = [("a".to_string(), vec!["s".to_string()])].into();
    let summary = summarize(&comparison(), &["s".to_string()], &sets_of);
    assert_eq!(summary.sets[0].1.places, [2, 0, 0, 0]);
}

#[test]
fn the_places_of_a_group_come_largest_first() {
    let lengths: Vec<usize> = places_of(&comparison(), Group::Helped).iter().map(|p| p.length).collect();
    assert_eq!(lengths, [4, 2]);
}
