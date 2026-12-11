//! A probe of how often the notes contradict the experts' chords: at each frame that the main expert labels,
//! whether a note outside the expert's chord is left unexplained as decoration, and why.
//! At a segment's first slice every sounding note is judged, and later only the notes struck.

use harmo::engine::chord::hooks::ChordSliceContext;
use harmo::rules::chord::fit::contradiction;
use harmo::score::frames::frame_slices;
use harmo::theory::label::Label;
use harmo_bench::runner::BenchPiece;
use rayon::prelude::*;
use std::collections::BTreeMap;

/// The tallies of one or more pieces.
#[derive(Default)]
pub struct Tallies {
    pub frames: u64,
    /// Frames whose main expert's chord a note contradicts, and those where every expert's is.
    pub contradicted: u64,
    pub all_contradicted: u64,
    /// Contradicted frames by the reason of the first contradicting note, and whether it is the melody's.
    pub reasons: BTreeMap<String, u64>,
}

pub fn probe(pieces: &[BenchPiece]) -> Tallies {
    let parts: Vec<Tallies> = pieces.par_iter().map(piece_tallies).collect();
    let mut sum = Tallies::default();
    for part in parts {
        sum.frames += part.frames;
        sum.contradicted += part.contradicted;
        sum.all_contradicted += part.all_contradicted;
        for (reason, n) in part.reasons {
            *sum.reasons.entry(reason).or_default() += n;
        }
    }
    sum
}

/// Returns why a note contradicts the label's chord at `frame`, if one does, with whether it is the melody's;
/// `None` where the analysis does not label the frame.
fn judged(
    piece: &BenchPiece,
    labels: &[Option<Label>],
    at: &[usize],
    frame: usize,
) -> Option<Option<(&'static str, bool)>> {
    let label = labels.get(frame).copied().flatten()?;
    let mut first = frame;
    while first > 0 && labels[first - 1] == Some(label) {
        first -= 1;
    }
    let (slice, opening) = (at[frame], at[first]);
    let context = ChordSliceContext::at(&piece.slices, slice, label.chord(), slice == opening);
    let found = context.slice.notes.iter().find_map(|note| {
        let is_judged = slice == opening || note.attacked;
        if !is_judged {
            return None;
        }
        contradiction(&context, note).map(|reason| (reason, note.melody))
    });
    Some(found)
}

fn piece_tallies(piece: &BenchPiece) -> Tallies {
    let analyses: Vec<&[Option<Label>]> =
        piece.analyses.iter().map(|(_, labels)| labels.as_slice()).collect();
    let count = analyses[0].len();
    let at = frame_slices(&piece.slices, count);
    let mut tallies = Tallies::default();
    for frame in 0..count {
        if analyses[0][frame].is_none() {
            continue;
        }
        tallies.frames += 1;
        let verdicts: Vec<Option<(&'static str, bool)>> =
            analyses.iter().filter_map(|labels| judged(piece, labels, &at, frame)).collect();
        if let Some(Some((reason, melody))) = verdicts.first() {
            tallies.contradicted += 1;
            let name = format!("{reason}{}", if *melody { " (melody)" } else { "" });
            *tallies.reasons.entry(name).or_default() += 1;
        }
        if verdicts.iter().all(Option::is_some) {
            tallies.all_contradicted += 1;
        }
    }
    tallies
}

/// Prints the tallies.
pub fn print(tallies: &Tallies) {
    let share = |n: u64| 100.0 * n as f64 / tallies.frames.max(1) as f64;
    println!("labelled frames: {}", tallies.frames);
    println!(
        "main expert's chord contradicted: {:.2}%; every expert's: {:.2}%",
        share(tallies.contradicted),
        share(tallies.all_contradicted)
    );
    for (reason, n) in &tallies.reasons {
        println!("  {reason}: {:.2}%", share(*n));
    }
}
