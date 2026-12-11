//! `harmo probe-nonchord-tones`.

use crate::args::Args;
use crate::corpus::{expand_sets, load};
use harmo_probes::nonchord_tones::{print, probe};

pub fn run(args: &Args) -> Result<(), String> {
    let sets = expand_sets(&args.values("set"), &["tune"]);
    let pieces = load(args, &sets)?;
    print(&probe(&pieces));
    Ok(())
}
