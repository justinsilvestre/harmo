//! The `notes` command: prints the notes of each slice in a stretch of a score, lowest first, and on request what
//! the texture hears there.

use crate::args::Args;
use harmo::heard::lagged_slice;
use harmo::pitch::tpc_name;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, SliceNote, slice_score};
use harmo::score::texture::hearing::StopReason;
use harmo::score::texture::{AloneTest, Hearing, Why};
use std::path::Path;

/// Prints each slice from the first measure named to the last, with its place, metric level and notes.
/// A note struck with the slice is marked `*`; one held from before is not. With `--hearing`, each slice is followed
/// by the notes the texture hears there besides those sounding, and those a turn's end stops, as heard once the
/// readings of the slice are offered (`--offer-lag`, two quarter notes by default); `--moves-alone N` reads the
/// test that a line moves on its own by `AloneTest::from_setting`.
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
    let test = AloneTest::from_setting(args.number("moves-alone")?.unwrap_or(0.0) as u8);
    let hearing = args.has("hearing").then(|| Hearing::new(&slices, test));
    let lag = args.number("offer-lag")?.unwrap_or(2.0);
    for (index, slice) in slices.iter().enumerate().filter(|(_, s)| (from..=to).contains(&s.measure)) {
        println!("{}", slice_line(&score, slice));
        if let Some(hearing) = &hearing {
            for line in hearing_lines(&score, (&slices, index), hearing, lagged_slice(&slices, index, lag)) {
                println!("    {line}");
            }
        }
    }
    Ok(())
}

/// Returns a line for each implied voice heard at slice `index` once slice `report` has sounded, and for each that
/// a turn's end stops there.
pub fn hearing_lines(
    score: &Score,
    (slices, index): (&[Slice], usize),
    hearing: &Hearing,
    report: usize,
) -> Vec<String> {
    let place = |slice: usize| place_of(score, &slices[slice]);
    let mut lines = Vec::new();
    for heard in hearing.heard_at(slices, index, report) {
        if let Why::ImpliedVoice { struck, returns } = heard.why {
            let name = note_name(&heard.note);
            lines.push(format!(
                "heard {name} struck {}: its line left it by leap and came back {}",
                place(struck),
                place(returns)
            ));
        }
    }
    for stopped in hearing.stopped_at(index, report) {
        let (what, began) = match stopped.stop.why {
            StopReason::Return { turn_began } => ("its line came back", turn_began),
            StopReason::Lower { turn_began } => ("its line struck below it", turn_began),
            StopReason::NextTurn { turn_began } => ("the next turn began", turn_began),
        };
        lines.push(format!(
            "not heard {} struck {}: the turn begun {} ended {} where {what}",
            note_name(&stopped.note),
            place(stopped.struck),
            place(began),
            place(stopped.stop.at)
        ));
    }
    lines
}

fn note_name(note: &SliceNote) -> String {
    format!("{}{}", tpc_name(note.tpc), note.midi / 12 - 1)
}

fn place_of(score: &Score, slice: &Slice) -> String {
    let measure = &score.measures[slice.measure];
    format!("m{} {}", measure.number, slice.start - measure.start + 1.0)
}

fn slice_line(score: &Score, slice: &Slice) -> String {
    let measure = &score.measures[slice.measure];
    let beat = slice.start - measure.start + 1.0;
    let notes: Vec<String> = slice
        .notes
        .iter()
        .map(|n| format!("{}{}", note_name(n), if n.attacked { "*" } else { "" }))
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
