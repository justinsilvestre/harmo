//! The table that `bench --frames FILE` writes: for each stretch of a piece where the experts' labels and the
//! readings offered stay the same, the experts' labels, the best verdict offered and the readings offered as judged at the end of the piece, so
//! that frames can be tallied by the expert's label without reading the scores again.

use super::offered::lists::{Offer, label_text, letter};
use super::report::RunRecord;
use super::runner::BenchPiece;
use crate::compare_runs::position::{number_text, place_of};
use harmo::score::frames::FRAME;
use harmo::theory::label::Label;
use std::collections::HashMap;
use std::fmt::Write as _;

pub const HEADER: &str =
    "piece\tfirst_frame\tframes\ttime\tplace\tmain\tsecond\tsecond_analyst\tbest\toffered\tthin";

/// Writes the table of a run, one row per stretch of labelled frames, as tab-separated text with a header.
pub fn table(pieces: &[BenchPiece], record: &RunRecord) -> Result<String, String> {
    let by_id: HashMap<&str, &BenchPiece> = pieces.iter().map(|piece| (piece.id.as_str(), piece)).collect();
    let mut text = format!("{HEADER}\n");
    for piece_record in &record.pieces {
        let (Some(piece), Some(judged)) = (by_id.get(piece_record.id.as_str()), &piece_record.judged.at_end)
        else {
            continue;
        };
        for run in judged.lists.decode()? {
            piece_rows(&mut text, piece, run.first..run.first + run.length, &run.offers);
        }
    }
    Ok(text)
}

/// Writes the rows of one run of frames with the same offers, split where an expert's label changes or the
/// notes come to state a chord or cease to.
fn piece_rows(text: &mut String, piece: &BenchPiece, frames: std::ops::Range<usize>, offers: &[Offer]) {
    let label_at = |expert: usize, frame: usize| -> Option<Label> {
        piece.analyses.get(expert).and_then(|(_, labels)| labels.get(frame).copied().flatten())
    };
    let labels_at = |frame: usize| (label_at(0, frame), label_at(1, frame), piece.thin.get(frame).copied());
    let mut first = frames.start;
    while first < frames.end {
        let labels = labels_at(first);
        let end = (first + 1..frames.end).find(|&frame| labels_at(frame) != labels).unwrap_or(frames.end);
        let text_of = |label: Option<Label>| label.as_ref().map_or(String::new(), label_text);
        let best = offers.iter().map(|offer| offer.verdicts[0]).min().map_or('-', letter);
        let offered: Vec<String> = offers
            .iter()
            .map(|offer| {
                let letters: String = offer.verdicts.iter().map(|c| letter(*c)).collect();
                format!("{} {letters}", label_text(&offer.label))
            })
            .collect();
        let second_analyst = piece.analyses.get(1).map_or("", |(name, _)| name.as_str());
        let _ = writeln!(
            text,
            "{}\t{first}\t{}\t{}\t{}\t{}\t{}\t{second_analyst}\t{best}\t{}\t{}",
            piece.id,
            end - first,
            number_text(first as f64 * FRAME),
            place_of(&piece.measures, first).unwrap_or_default(),
            text_of(labels.0),
            text_of(labels.1),
            offered.join(", "),
            if labels.2 == Some(true) { "thin" } else { "" },
        );
        first = end;
    }
}
