//! `harmo probe-key-play`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo::score::frames::FRAME;
use harmo_bench::compare_runs::position::place_at;
use harmo_bench::offered::lists::label_text;
use harmo_probes::key_play::{print, probe};

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    let tallies = probe(&pieces);
    print(&tallies);
    let Some(count) = args.number("sample")? else { return Ok(()) };
    let step = (tallies.places.len() / (count as usize).max(1)).max(1);
    for (piece, frame, key, label, kind, removed) in tallies.places.iter().step_by(step).take(count as usize)
    {
        let piece = &pieces[*piece];
        let place = |frame: usize| place_at(&piece.measures, frame as f64 * FRAME).unwrap_or_default();
        let removed =
            removed.map_or(String::new(), |(at, by)| format!("\tby {} at {}", label_text(&by), place(at)));
        println!("{}\t{}\t{}\t{}\t{}{removed}", piece.id, place(*frame), key.name(), label_text(label), kind);
    }
    Ok(())
}
