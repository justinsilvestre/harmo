//! Draws a seeded random sample of the places where the test by kind contradicts the main expert's chord,
//! and describes each note with the notes before and after it in its line.

use super::{Place, motion_text};
use harmo::pitch::tpc_name;
use harmo::rules::chord::nonchord_tone::NoteLine;
use harmo::score::lines::{Adjacent, next_in_line, onset_index, previous_in_line};
use harmo::score::slicing::SliceNote;
use harmo_bench::compare_runs::position::place_at;
use harmo_bench::offered::lists::label_text;
use harmo_bench::runner::BenchPiece;

/// Returns `count` places drawn from `places` by `seed`, the same seed drawing the same places.
pub fn draw(places: &[Place], count: usize, seed: u64) -> Vec<Place> {
    let mut keyed: Vec<(u64, Place)> = places
        .iter()
        .map(|place| (mix(seed, place.piece as u64, (place.slice * 64 + place.note) as u64), *place))
        .collect();
    keyed.sort_by_key(|(key, _)| *key);
    keyed.into_iter().take(count).map(|(_, place)| place).collect()
}

/// Writes one line for a place: the piece, MEASURE.BEAT, the expert's label, the note with how it is approached
/// and left, and the notes before and after it in its line with where each begins.
pub fn describe(pieces: &[BenchPiece], place: &Place) -> String {
    let piece = &pieces[place.piece];
    if let Some(reason) = place.whole {
        let at = place_at(&piece.measures, place.frame as f64 * super::FRAME).unwrap_or_default();
        return format!("{}\t{}\t{}\t{reason}", piece.id, at, label_text(&place.label));
    }
    let slices = &piece.slices;
    let note = slices[place.slice].notes[place.note];
    let at = |slice: usize| place_at(&piece.measures, slices[slice].start).unwrap_or_default();
    let onset = onset_index(slices, place.slice, &note);
    let held_into_chord = !note.attacked;
    let line = NoteLine::of(slices, place.slice, &note);
    let previous = match previous_in_line(slices, place.slice, &note) {
        Adjacent::Note { slice, index } => {
            let before = slices[slice].notes[index];
            format!("{} from {}", pitch_text(&before), at(onset_index(slices, slice, &before)))
        }
        _ => "silence".to_string(),
    };
    let next = match next_in_line(slices, place.slice, &note, f64::INFINITY) {
        Adjacent::Note { slice, index } => {
            format!("{} at {}", pitch_text(&slices[slice].notes[index]), at(slice))
        }
        _ => "silence".to_string(),
    };
    format!(
        "{}\t{}\t{}\t{} from {}{}\t{}\tprevious {previous}\tnext {next}",
        piece.id,
        place_at(&piece.measures, place.frame as f64 * super::FRAME).unwrap_or_default(),
        label_text(&place.label),
        pitch_text(&note),
        at(onset),
        if held_into_chord { " (held into the label)" } else { "" },
        motion_text(&line, held_into_chord),
    )
}

/// Writes a note as its spelled name and octave, such as `F#4`.
fn pitch_text(note: &SliceNote) -> String {
    format!("{}{}", tpc_name(note.tpc), note.midi.div_euclid(12) - 1)
}

fn mix(seed: u64, piece: u64, item: u64) -> u64 {
    let mut value = seed ^ piece.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ item.rotate_left(24);
    for (shift, factor) in [(30, 0xBF58_476D_1CE4_E5B9_u64), (27, 0x94D0_49BB_1331_11EB)] {
        value = (value ^ (value >> shift)).wrapping_mul(factor);
    }
    value ^ (value >> 31)
}
