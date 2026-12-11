//! Tests of `harmo_bench::differences::tally::drawn`.

use harmo_bench::differences::tally::drawn::{DRAWN_LIMIT, DrawnPlace, draw_key, keep_drawn};

fn place(first: usize, frames: u64) -> DrawnPlace {
    let piece = "piece".to_string();
    let key = draw_key(&piece, first, frames);
    let (at, expert, engine) = (format!("{first}.1"), String::new(), String::new());
    DrawnPlace { piece, at, frames, expert, engine, key }
}

#[test]
fn a_draw_key_depends_only_on_the_piece_the_first_frame_and_the_frames() {
    assert_eq!(draw_key("piece", 7, 3), draw_key("piece", 7, 3));
}

#[test]
fn a_longer_span_gets_a_smaller_key_from_the_same_place() {
    assert!(draw_key("piece", 7, 6) < draw_key("piece", 7, 3));
}

#[test]
fn the_draw_keeps_at_most_its_limit() {
    let mut places = Vec::new();
    let more: Vec<DrawnPlace> = (0..DRAWN_LIMIT * 2).map(|first| place(first, 1)).collect();
    keep_drawn(&mut places, &more);
    assert_eq!(places.len(), DRAWN_LIMIT);
}

#[test]
fn the_draw_does_not_depend_on_the_order_places_are_added() {
    let all: Vec<DrawnPlace> = (0..DRAWN_LIMIT * 2).map(|first| place(first, 1 + first as u64 % 5)).collect();
    let (mut forward, mut backward) = (Vec::new(), Vec::new());
    all.iter().for_each(|p| keep_drawn(&mut forward, std::slice::from_ref(p)));
    all.iter().rev().for_each(|p| keep_drawn(&mut backward, std::slice::from_ref(p)));
    let ats = |places: &[DrawnPlace]| places.iter().map(|p| p.at.clone()).collect::<Vec<_>>();
    assert_eq!(ats(&forward), ats(&backward));
}
