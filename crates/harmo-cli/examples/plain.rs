use harmo::{engine::search::analyze, heard::Heard, offers::offered::closure::hear_offered};
use harmo_cli::{args::Args, probe::{Setup, setup}};
use rayon::prelude::*;
use std::{collections::{BTreeSet, HashSet}, io::Write, sync::Mutex};
fn main() {
    let args = Args::parse(std::env::args().skip(1));
    let Setup { pieces, rules, config } = setup(&args, "tune", harmo::rules::default_rules()).unwrap();
    let list = std::fs::read_to_string(args.value("list").unwrap()).unwrap();
    let wanted: HashSet<&str> = list.lines().collect();
    let out = Mutex::new(std::fs::File::create(args.value("to").unwrap()).unwrap());
    pieces.par_iter().filter(|p| wanted.contains(p.id.as_str())).for_each(|p| {
        let analysis = analyze(&p.slices, &rules, &config.offers.engine);
        let hearings = hear_offered(Heard::moments(&analysis, &p.slices, config.offers.settled_lag).map(|h| h.with_bars(&p.measures)), &config.offers);
        let offers: BTreeSet<(usize, &str, String)> = hearings.iter().enumerate().flat_map(|(at, hs)| hs.iter().flat_map(move |h| h.cadences_now().map(move |c| (at, c.kind.abbreviation(), c.key.name())).collect::<Vec<_>>())).collect();
        let ends: Vec<usize> = hearings.iter().enumerate().filter(|(_, h)| h.iter().any(|h| h.ends_phrase)).map(|(at, _)| at).collect();
        writeln!(out.lock().unwrap(), "{}", serde_json::json!({"piece": p.id, "offers": offers, "ends": ends})).unwrap();
    });
}
