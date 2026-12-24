//! The `table` command: for one moment of a score, a row for each reading considered and a column for each step it went
//! through, with what stopped it; or as JSON, the tables of every moment.

pub mod document;
pub mod experts;
pub mod print;
pub mod words;

use crate::analyze::{ScoreSearch, search_score_with};
use crate::args::Args;
use crate::explain::trace::label_named;
use crate::explain::trace::words::Music;
use crate::explain::{as_figure_in_key, slice_at};
use document::{TableOutput, Tables};
use experts::ExpertReadings;
use harmo::considered::considered;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use rayon::prelude::*;
use std::path::Path;

pub fn run(args: &Args) -> Result<(), String> {
    let path = Path::new(args.positional(0).ok_or("table needs a score path")?);
    let score = read_score(path)?;
    let search = search_recording(args, &score)?;
    let moments = match args.positional(1) {
        Some(place) => vec![slice_at(&score, &search, place)?],
        None if args.has("json") => (0..search.slices.len()).collect(),
        None => return Err("table needs a place, as MEASURE.BEAT (such as 15.2), or --json for all".into()),
    };
    let experts = ExpertReadings::of_score(args, path, &score);
    let asked = readings_named(args, &search)?;
    let config = offered_by(args, &search);
    let tables = tables((&search, &config), &score, &moments, (&asked, &experts, args.has("all")));
    if args.has("json") {
        println!("{}", serde_json::to_string(&tables).map_err(|e| e.to_string())?);
        return Ok(());
    }
    print::print(&tables, (&score, &search.slices), &asked);
    Ok(())
}

/// Searches a score with the settings of the command line, recording what each step decides.
pub fn search_recording(args: &Args, score: &Score) -> Result<ScoreSearch, String> {
    search_score_with(args, score, |config| config.offers.engine.record_decisions = true)
}

/// The settings by which the table's readings are offered: once settled, as `explain` shows them, unless `--offer-lag` gives
/// the delay.
pub fn offered_by(args: &Args, search: &ScoreSearch) -> OfferConfig {
    match args.value("offer-lag") {
        Some(_) => search.config.offers.clone(),
        None => search.config.offers.settled(),
    }
}

/// Returns the tables of some moments, each with a row for every reading `asked` about and every expert's reading there.
pub fn tables(
    (search, config): (&ScoreSearch, &OfferConfig),
    score: &Score,
    moments: &[usize],
    (asked, experts, all): (&[Label], &ExpertReadings, bool),
) -> TableOutput {
    let music = Music { score, slices: &search.slices, offered: &[], elsewhere: &[] };
    let lag = config.offer_lag;
    let moment = |&at: &usize| {
        let heard = Heard::at(&search.analysis, &search.slices, at, lag);
        let experts = experts.at(search.slices[at].start);
        let named: Vec<Label> = asked.iter().chain(&experts).copied().collect();
        (heard, considered(&heard, &search.rules, config, &named), experts)
    };
    let found: Vec<_> = moments.par_iter().map(moment).collect();
    let mut tables = Tables::new(music, lag);
    for (heard, rows, experts) in &found {
        tables.add(heard, rows, (asked, experts, all));
    }
    tables.finish()
}

/// Returns the readings that `--reading` names, written `FIGURE in KEY` or `KEY: FIGURE`.
fn readings_named(args: &Args, search: &ScoreSearch) -> Result<Vec<Label>, String> {
    let named = |name: &String| {
        let name = as_figure_in_key(name);
        let key = name.rsplit_once(" in ").ok_or(format!("name the key too, as in \"{name} in C\""))?.1;
        let default = harmo_bench::offered::lists::parse_key(key).ok_or(format!("no key is named {key}"))?;
        let tonic = harmo::theory::chord::Chord::new(default.tonic, harmo::theory::chord::Quality::Major);
        let default = Label::new(default, None, tonic, default.tonic);
        label_named(&name, default, search).ok_or(format!("the vocabulary writes no reading named {name}"))
    };
    args.values("reading").iter().map(named).collect()
}
