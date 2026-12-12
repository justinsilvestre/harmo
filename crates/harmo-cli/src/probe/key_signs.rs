//! `harmo probe-key-signs`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo::score::frames::FRAME;
use harmo_bench::compare_runs::position::place_at;
use harmo_bench::offered::lists::label_text;
use harmo_probes::key_signs::{print, probe};

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    if args.has("lapse") {
        let (frames, out) = harmo_probes::key_signs::lapse::probe(&pieces);
        harmo_probes::key_signs::lapse::print(frames, &out);
        return Ok(());
    }
    let tallies = probe(&pieces);
    print(&tallies);
    let Some(count) = args.number("sample")? else { return Ok(()) };
    let seed = args.number("seed")?.unwrap_or(1.0) as u64;
    let mut places: Vec<_> = tallies.places.iter().filter(|p| p.before.is_some()).collect();
    places.sort_by_key(|p| mix(seed, p.piece as u64, p.frame as u64));
    for place in places.into_iter().take(count as usize) {
        let piece = &pieces[place.piece];
        let at = place_at(&piece.measures, place.frame as f64 * FRAME).unwrap_or_default();
        println!(
            "{}\t{}\tfrom {}\t{}\t{} frames out\t{}",
            piece.id,
            at,
            place.before.map_or("-".into(), |k| k.name()),
            label_text(&place.label),
            place.frames_out,
            place.kind
        );
    }
    Ok(())
}

fn mix(seed: u64, piece: u64, item: u64) -> u64 {
    let mut value = seed ^ piece.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ item.rotate_left(24);
    value = (value ^ (value >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    value ^ (value >> 31)
}
