//! The `table` command: for one moment of a score, a row for each reading considered and a column for each step it went
//! through, with what stopped it; or as JSON, the tables of every moment.

pub mod beside;
pub mod document;
pub mod print;
pub mod words;

use crate::analyze::{ScoreSearch, search_score_with};
use crate::args::Args;
use crate::explain::slice_at;
use crate::explain::trace::words::Music;
use beside::{Beside, reading_named};
use document::{TableOutput, Tables};
use harmo::considered::considered;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::output::beneath::{BeneathOutput, beneath_of};
use harmo::output::key_beneath::{KeyBeneathOutput, keys_beneath_of};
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
    let beside = Beside::of_score(args, path, &score);
    let asked = readings_named(args, &search)?;
    let config = offered_by(args, &search);
    let tables = tables((&search, &config), &score, &moments, (&asked, &beside, args.has("all")));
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

/// Returns the tables of some moments, each with a row for every reading `asked` about, every expert's
/// reading there and every reading that judges were asked about there.
pub fn tables(
    (search, config): (&ScoreSearch, &OfferConfig),
    score: &Score,
    moments: &[usize],
    (asked, beside, all): (&[Label], &Beside, bool),
) -> TableOutput {
    let music = Music { score, slices: &search.slices };
    let lag = config.offer_lag;
    let moment = |&at: &usize| {
        let heard = Heard::at(&search.analysis, &search.slices, at, lag);
        let known = beside.at(search, at);
        let named: Vec<Label> = asked.iter().copied().chain(known.readings(search)).collect();
        (heard, considered(&heard, &search.rules, config, &named), (named, known))
    };
    let found: Vec<_> = moments.par_iter().map(moment).collect();
    let mut tables = Tables::new((music, &search.rules), lag);
    let beneath = beneath_of(score, (&search.analysis, &search.slices), &search.config.offers);
    let is_asked = |found: &BeneathOutput| moments.iter().any(|&at| found.covers(at));
    tables.go_on_beneath(beneath.into_iter().filter(is_asked).collect());
    let within = keys_beneath_of(score, (&search.analysis, &search.slices), &search.config.offers);
    let is_asked = |found: &KeyBeneathOutput| moments.iter().any(|&at| found.covers(at));
    tables.go_on_within(within.into_iter().filter(is_asked).collect());
    for (heard, rows, (named, known)) in &found {
        tables.add(heard, rows, (named, known, all));
    }
    tables.finish()
}

/// Returns the readings that `--reading` names, written `FIGURE in KEY` or `KEY: FIGURE`.
fn readings_named(args: &Args, search: &ScoreSearch) -> Result<Vec<Label>, String> {
    let named = |name: &String| {
        let name = match name.rsplit_once(" in ") {
            Some((figure, key)) => format!("{key}: {figure}"),
            None => name.clone(),
        };
        reading_named(&name, search)
            .ok_or(format!("the vocabulary writes no reading named \"{name}\", as KEY: FIGURE"))
    };
    args.values("reading").iter().map(named).collect()
}
