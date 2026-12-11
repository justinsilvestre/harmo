use harmo::memory::MemoryParams;
use harmo::memory::pitch::PITCH;
use harmo::memory::pitch::PitchMemory;
use harmo::pitch::pitch_class;
use harmo::pitch::tpc_from_name;
use harmo::rules::key::modal_minor::*;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;

/// Builds a four-quarter-note slice whose notes rise from the first name.
fn slice(start: f64, names: &[&str]) -> Slice {
    let notes = names
        .iter()
        .enumerate()
        .map(|(i, name)| SliceNote {
            voice: 1,
            tpc: tpc_from_name(name).unwrap(),
            midi: 48 + 4 * i as i32,
            attacked: true,
            onset_level: 0,
            part: 0,
            melody: false,
        })
        .collect();
    Slice {
        start,
        duration: 4.0,
        notes,
        measure: start as usize / 4,
        metric_level: 0,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
    }
}

fn is_modal(slices: &[Slice], index: usize, tonic: &str) -> bool {
    let memory = PitchMemory::of_every_slice(slices, MemoryParams::default().of(&PITCH));
    let tonic = pitch_class(tpc_from_name(tonic).unwrap()) as usize;
    is_modal_minor(&memory[index], &slices[index], tonic, 64.0)
}

#[test]
fn a_minor_key_is_modal_once_its_leading_tone_has_faded() {
    let slices = [slice(0.0, &["E", "G#", "B"]), slice(80.0, &["G", "B", "D"])];
    assert!(is_modal(&slices, 1, "A"));
}

#[test]
fn a_minor_key_whose_leading_tone_never_sounded_is_not_modal() {
    let slices = [slice(0.0, &["C", "E", "G"]), slice(80.0, &["G", "B", "D"])];
    assert!(!is_modal(&slices, 1, "A"));
}

#[test]
fn a_minor_key_whose_leading_tone_sounded_recently_is_not_modal() {
    let slices = [slice(0.0, &["E", "G#", "B"]), slice(40.0, &["G", "B", "D"])];
    assert!(!is_modal(&slices, 1, "A"));
}

#[test]
fn a_leading_tone_still_to_come_does_not_count_as_recent() {
    let slices = [slice(0.0, &["E", "G#", "B"]), slice(80.0, &["G", "B", "D"]), slice(84.0, &["G#"])];
    assert!(is_modal(&slices, 1, "A"));
}

#[test]
fn a_piece_opening_on_a_minor_triad_makes_its_key_modal() {
    let slices = [slice(0.0, &["A", "C", "E"]), slice(4.0, &["G", "B", "D"])];
    assert!(is_modal(&slices, 1, "A"));
}

#[test]
fn a_minor_triad_over_its_third_does_not_establish_its_key() {
    let slices = [slice(0.0, &["C", "E", "A"]), slice(4.0, &["G", "B", "D"])];
    assert!(!is_modal(&slices, 1, "A"));
}
