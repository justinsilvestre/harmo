use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::surface::counts::*;
use harmo_bench::surface::fit::{HardShape, SurfaceClass};

fn label(root: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse("C", "major").unwrap(), None, chord, chord.root)
}

#[test]
fn the_hard_class_sums_its_shapes() {
    let counts = SurfaceCounts {
        thin: ClassCounts { frames: 2, ..Default::default() },
        third: ClassCounts { frames: 3, ..Default::default() },
        ..Default::default()
    };
    assert_eq!(counts.hard().frames, 5);
}

#[test]
fn a_frame_counts_in_its_class() {
    let classes = [Some(SurfaceClass::Hard(HardShape::Third))];
    let counts = count_surface(&classes, &[Some(label("G"))], (&[Some(label("G"))], None));
    assert_eq!(counts.third.root, 1);
}

#[test]
fn the_top_reading_matches_the_consensus_only_where_the_analysts_agree() {
    let main = [Some(label("G"))];
    let counts = count_surface(&[Some(SurfaceClass::Clear)], &main, (&main, Some(&[Some(label("E"))])));
    assert_eq!((counts.clear.paired, counts.clear.consensus_root), (1, 0));
}
