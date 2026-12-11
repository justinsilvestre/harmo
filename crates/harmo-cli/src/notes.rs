//! The `notes` command: prints the notes of each slice in a stretch of a score, lowest first.

use crate::args::Args;
use harmo::pitch::tpc_name;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use std::path::Path;

/// Prints each slice from the first measure named to the last, with its place, metric level and notes.
/// A note struck with the slice is marked `*`; one held from before is not.
pub fn run(args: &Args) -> Result<(), String> {
    let path = args.positional(0).ok_or("notes needs a score and a first and last measure")?;
    let first = args.positional(1).ok_or("notes needs a first measure")?;
    let last = args.positional(2).unwrap_or(first);
    let score = read_score(Path::new(path))?;
    let slices = slice_score(&score);
    let index_of = |number: &str| match number {
        "start" => Some(0),
        "end" => score.measures.len().checked_sub(1),
        _ => score.measures.iter().position(|m| m.number == number),
    };
    let from = index_of(first).ok_or("no such first measure")?;
    let to = index_of(last).ok_or("no such last measure")?;
    for slice in slices.iter().filter(|s| (from..=to).contains(&s.measure)) {
        println!("{}", slice_line(&score, slice));
    }
    Ok(())
}

fn slice_line(score: &Score, slice: &Slice) -> String {
    let measure = &score.measures[slice.measure];
    let beat = slice.start - measure.start + 1.0;
    let notes: Vec<String> = slice
        .notes
        .iter()
        .map(|n| format!("{}{}{}", tpc_name(n.tpc), n.midi / 12 - 1, if n.attacked { "*" } else { "" }))
        .collect();
    format!(
        "m{:<5} {:<6} {:>7.3} len {:<5} level {}  {}",
        measure.number,
        format!("{beat}"),
        slice.start,
        slice.duration,
        slice.metric_level,
        notes.join(" ")
    )
}
