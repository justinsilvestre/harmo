use harmo::offers::layer::{ChordName, LayerOffers};
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::layer::coverage::*;

fn label(key: &str, root: &str) -> Label {
    let chord = Chord::new(tpc_from_name(root).unwrap(), Quality::Major);
    Label::new(Key::parse(key, "major").unwrap(), None, chord, chord.root)
}

fn offers(keys: &[&str], roots: &[&str]) -> LayerOffers {
    LayerOffers {
        keys: keys.iter().map(|k| Key::parse(k, "major").unwrap()).collect(),
        chords: roots.iter().map(|r| ChordName::of(&label("C", r))).collect(),
        numerals: vec![label("C", "G")],
    }
}

/// Analysts read G in C and in G; the engine offers both keys but only one chord.
fn coverage() -> LayerCoverage {
    let mut coverage = LayerCoverage::default();
    coverage.add_frame(&offers(&["C", "G"], &["G"]), (&label("C", "G"), &label("G", "G")));
    coverage
}

#[test]
fn both_keys_offered_count_where_the_keys_differ() {
    assert_eq!(coverage().summary().coverage[0], 1.0);
}

#[test]
fn a_chord_both_analysts_share_is_no_disagreement() {
    assert_eq!(coverage().disagreements[1], 0);
}

#[test]
fn a_numeral_needs_both_analysts_readings_offered() {
    assert_eq!(coverage().offered_both[2], 0);
}

#[test]
fn mean_offered_counts_each_layer() {
    assert_eq!(coverage().summary().mean_offered, vec![2.0, 1.0, 1.0]);
}
