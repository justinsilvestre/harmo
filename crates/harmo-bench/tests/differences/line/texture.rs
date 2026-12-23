use harmo::pitch::tpc_from_name;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo_bench::differences::line::texture::*;

/// Builds consecutive slices from (duration, spelled pitches) pairs; an empty list is a rest.
fn slices(spec: &[(f64, &[&str])]) -> Vec<Slice> {
    let mut start = 0.0;
    let mut built = Vec::new();
    for (duration, names) in spec {
        let note = |name: &&str| SliceNote {
            tpc: tpc_from_name(name).unwrap(),
            midi: 60,
            attacked: true,
            onset_level: 0,
            part: 0,
            voice: 1,
            melody: false,
        };
        let notes = names.iter().map(note).collect();
        built.push(Slice {
            start,
            duration: *duration,
            notes,
            measure: 0,
            metric_level: 0,
            phrase: 0,
            key_signature: None,
            replaces_ending: None,
            crossed: vec![],
        });
        start += duration;
    }
    built
}

fn textures(spec: &[(f64, &[&str])]) -> Vec<LineTexture> {
    find_line_stretches(&slices(spec)).iter().map(|s| s.texture).collect()
}

#[test]
fn a_line_of_a_beat_or_more_is_a_single_line() {
    assert_eq!(textures(&[(0.5, &["G#"]), (0.5, &["B"]), (1.0, &["G#"])]), [LineTexture::Line]);
}

#[test]
fn a_passage_mostly_in_octaves_is_a_unison() {
    assert_eq!(textures(&[(1.0, &["C#", "C#"]), (0.5, &["E"])]), [LineTexture::Unison]);
}

#[test]
fn a_brief_note_with_chords_on_both_sides_lies_between_chords() {
    let spec: &[(f64, &[&str])] = &[(1.0, &["C", "E", "G"]), (0.5, &["F"]), (1.0, &["C", "E", "G"])];
    assert_eq!(textures(spec), [LineTexture::BetweenChords]);
}

#[test]
fn a_brief_note_after_a_rest_is_brief() {
    let spec: &[(f64, &[&str])] = &[(1.0, &[]), (0.5, &["F"]), (1.0, &["C", "E", "G"])];
    assert_eq!(textures(spec), [LineTexture::Brief]);
}

#[test]
fn a_rest_inside_a_line_joins_its_notes_into_one_stretch() {
    let spec: &[(f64, &[&str])] = &[(0.5, &["C"]), (0.25, &[]), (0.5, &["D"])];
    assert_eq!(find_line_stretches(&slices(spec))[0].slices, 0..3);
}

#[test]
fn a_rest_after_a_line_is_left_out_of_its_stretch() {
    let spec: &[(f64, &[&str])] = &[(0.5, &["C"]), (0.5, &["D"]), (2.0, &[])];
    assert_eq!(find_line_stretches(&slices(spec))[0].slices, 0..2);
}

#[test]
fn a_chord_ends_a_stretch() {
    let spec: &[(f64, &[&str])] = &[(1.0, &["C"]), (1.0, &["C", "E"]), (1.0, &["D"])];
    assert_eq!(find_line_stretches(&slices(spec)).len(), 2);
}
