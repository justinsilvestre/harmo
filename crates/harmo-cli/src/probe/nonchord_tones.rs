//! `harmo probe-nonchord-tones`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo_probes::nonchord_tones::{print, probe, sample};

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    let tallies = probe(&pieces);
    let Some(count) = args.number("sample")? else {
        print(&tallies);
        return Ok(());
    };
    let seed = args.number("seed")?.unwrap_or(1.0) as u64;
    let places = match args.value("test") {
        Some("figure") => &tallies.figure_places,
        Some("listener") => &tallies.listener.places,
        _ => &tallies.places,
    };
    for place in sample::draw(places, count as usize, seed) {
        println!("{}", sample::describe(&pieces, &place));
    }
    Ok(())
}
