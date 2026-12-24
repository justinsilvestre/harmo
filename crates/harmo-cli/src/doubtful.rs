//! The `doubtful` command: how the doubtful readings that a saved run of `bench` offers came to be offered, counted by the rule
//! that let them through each step and by what is wrong with them.

mod print;

use crate::args::Args;
use crate::config::{eval_config, judging_point};
use crate::corpus::{expand_sets, manifest};
use crate::judged::judgements;
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo_bench::doubtful::tally::Tally;
use harmo_bench::doubtful::{Told, tell};
use harmo_bench::judgements::Judgements;
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::manifest::{Manifest, ManifestPiece};
use harmo_bench::report::{self, PieceRecord, RunRecord};
use harmo_bench::runner::{EvalConfig, load_pieces};
use rayon::prelude::*;
use std::collections::HashMap;
use std::path::Path;

pub fn run(args: &Args) -> Result<(), String> {
    let path = args.positional(0).unwrap_or("runs/latest.json");
    let run = report::load(Path::new(path))?;
    let point = judging_point(args);
    if let Some(why) = run.why_not_judged_at(point) {
        return Err(format!("{path} cannot be read: {why}"));
    }
    let teller = Teller {
        manifest: manifest(args)?,
        judgements: judgements(args)?,
        rules: RuleSet::new(default_rules(), &load_overrides(args)?)?,
        config: eval_config(args)?,
        point,
    };
    let pieces = teller.pieces(args, &run);
    let is_json = args.has("json");
    let told = |(record, piece): &(&PieceRecord, &ManifestPiece)| -> Result<Tally, String> {
        let told = teller.tell(record, piece)?;
        if is_json {
            print_json(&record.id, &told)?;
        }
        let frames = record.judged.at(point).as_ref().map_or(0, |judged| judged.counts.frames as usize);
        Ok(Tally::of(&record.id, frames, &told))
    };
    // The pieces are taken one at a time, the slowest first, so that no thread is left with a long one at the end.
    let tally =
        pieces.par_iter().with_max_len(1).map(told).try_reduce(Tally::default, |a, b| Ok(a.merge(b)))?;
    if !is_json {
        let limit = args.number("limit")?.map_or(print::DEFAULT_LIMIT, |limit| limit as usize);
        print::print(&tally, (path, point, pieces.len()), (&teller.scores(), limit));
    }
    Ok(())
}

struct Teller {
    manifest: Manifest,
    judgements: Judgements,
    rules: RuleSet,
    config: EvalConfig,
    point: JudgingPoint,
}

impl Teller {
    /// The pieces of the run that `--set` and `--piece` name, those that took longest first.
    fn pieces<'a>(&'a self, args: &Args, run: &'a RunRecord) -> Vec<(&'a PieceRecord, &'a ManifestPiece)> {
        let sets = expand_sets(&args.values("set"), &["tune"]);
        let selected = self.manifest.select(&sets).into_iter().map(|piece| (piece.id.as_str(), piece));
        let selected: HashMap<&str, &ManifestPiece> = selected.collect();
        let text = args.value("piece").unwrap_or("");
        let records = run.pieces.iter().filter(|record| record.id.contains(text));
        let mut pieces: Vec<_> =
            records.filter_map(|record| Some((record, *selected.get(record.id.as_str())?))).collect();
        pieces.sort_by(|(a, _), (b, _)| b.seconds.total_cmp(&a.seconds));
        pieces
    }

    fn tell(&self, record: &PieceRecord, piece: &ManifestPiece) -> Result<Vec<Told>, String> {
        let (loaded, failed) = load_pieces(&self.manifest, &[piece]);
        let Some(loaded) = loaded.first() else { return Err(format!("could not load {failed:?}")) };
        let judged = record.judged.at(self.point).as_ref().ok_or("the run holds no readings offered")?;
        let verdicts = self.judgements.of_piece(&record.id);
        tell((loaded, verdicts), &judged.lists, (&self.rules, &self.config, self.point))
    }

    /// The path of each piece's score.
    fn scores(&self) -> HashMap<&str, String> {
        let path = |piece: &ManifestPiece| self.manifest.root.join(&piece.score).display().to_string();
        self.manifest.pieces.iter().map(|piece| (piece.id.as_str(), path(piece))).collect()
    }
}

/// Prints the readings of a piece, one JSON object to a line.
fn print_json(piece: &str, told: &[Told]) -> Result<(), String> {
    let line = |told: &Told| {
        let mut value = serde_json::to_value(told).map_err(|e| e.to_string())?;
        value["piece"] = piece.into();
        Ok(value.to_string() + "\n")
    };
    let lines: String = told.iter().map(line).collect::<Result<_, String>>()?;
    print!("{lines}");
    Ok(())
}
