//! The `compare-runs` command: where the readings offered in two saved bench runs differ, moment by moment, and
//! whether each difference helped or hurt.

use crate::args::Args;
use crate::config::judging_point;
use harmo::offers::config::SETTLED_LAG;
use harmo::score::musicxml::read_score;
use harmo_bench::compare_runs::experts::{EffectFilter, ExpertLabels};
use harmo_bench::compare_runs::frame_effect::{GROUPS, Group};
use harmo_bench::compare_runs::places::Place;
use harmo_bench::compare_runs::print::{LEGEND, PieceScores, place_json, print_group, print_summary};
use harmo_bench::compare_runs::summary::{Summary, places_of, summarize};
use harmo_bench::compare_runs::{Comparison, compare};
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::manifest::Manifest;
use harmo_bench::report::{self, RunRecord};
use harmo_bench::run_comparison::differences;
use harmo_bench::runner::load_pieces;
use rayon::prelude::*;
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

const USAGE: &str =
    "compare-runs needs the run before the change, and the run after it (runs/latest.json by default)";
/// The places printed in each group when `--limit` is not given.
const DEFAULT_LIMIT: usize = 10;

pub fn run(args: &Args) -> Result<(), String> {
    let before_path = args.positional(0).ok_or(USAGE)?;
    let after_path = args.positional(1).unwrap_or("runs/latest.json");
    let (before, after) = (report::load(Path::new(before_path))?, report::load(Path::new(after_path))?);
    let point = judging_point(args);
    for (path, run) in [(before_path, &before), (after_path, &after)] {
        if let Some(why) = run.why_not_judged_at(point) {
            return Err(format!("{path} cannot be compared: {why}.{}", other_point(&before, &after, point)));
        }
    }
    let comparison = compare(&before, &after, args.value("piece"), point)?;
    let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")))?;
    let sets_of: HashMap<String, Vec<String>> =
        manifest.pieces.iter().map(|piece| (piece.id.clone(), piece.sets.clone())).collect();
    let set_names: Vec<String> =
        after.sets.iter().map(|set| set.name.clone()).filter(|n| n != "all").collect();
    let summary = summarize(&comparison, &set_names, &sets_of);
    let default_limit = if args.has("json") { usize::MAX } else { DEFAULT_LIMIT };
    let limit = args.number("limit")?.map_or(default_limit, |limit| limit as usize);
    let filter = args.value("effect").map(EffectFilter::parse).transpose()?;
    let experts = expert_labels(&manifest, &comparison);
    let shown = |group: Group| -> Vec<&Place> {
        let places = places_of(&comparison, group).into_iter();
        places.filter(|place| filter.is_none_or(|filter| filter.keeps(place, &experts))).collect()
    };
    let scores =
        piece_scores(&manifest, GROUPS.iter().flat_map(|group| shown(*group).into_iter().take(limit)));
    if args.has("json") {
        for group in GROUPS {
            for place in shown(group).into_iter().take(limit) {
                println!("{}", place_json(place, &scores, &experts));
            }
        }
        println!("{}", serde_json::json!({ "summary": summary }));
    } else {
        print_header((before_path, &before), (after_path, &after), (&comparison, point), &summary);
        print_summary(&summary);
        if let Some(name) = args.value("effect") {
            println!("\nonly the places with the effect {name}");
        }
        for group in GROUPS {
            print_group(group, &shown(group), limit, &scores, &experts);
        }
    }
    Ok(())
}

/// Suggests the other judging point where both runs hold the readings offered then, or to bench again.
fn other_point(before: &RunRecord, after: &RunRecord, point: JudgingPoint) -> &'static str {
    let is_held = |point: JudgingPoint| before.is_judged_at(point) && after.is_judged_at(point);
    match point {
        JudgingPoint::End if is_held(JudgingPoint::TwoBars) => {
            " Both runs hold the readings offered two bars after each moment: add --two-bars to compare those."
        }
        JudgingPoint::TwoBars if is_held(JudgingPoint::End) => {
            " Both runs hold the readings offered at the end of the piece: leave out --two-bars to compare those."
        }
        _ => " Run harmo bench again with the engine it measured to make a run that does.",
    }
}

fn print_header(
    before: (&str, &RunRecord),
    after: (&str, &RunRecord),
    (comparison, point): (&Comparison, JudgingPoint),
    summary: &Summary,
) {
    println!("before: {} ({}), after: {} ({})", before.0, before.1.label, after.0, after.1.label);
    let when = point.text(after.1.settings.get("settled_lag").copied().unwrap_or(SETTLED_LAG));
    let (all, pieces) = (&summary.all, comparison.paired_frames.len());
    println!(
        "readings offered at each moment, judged {when}, at {} labelled frames of {pieces} pieces",
        all.labelled
    );
    let differing: usize = all.frames.iter().sum();
    let places: usize = all.places.iter().sum();
    println!("they differ at {differing} frames ({:.2}%), in {places} places", all.share(differing));
    if comparison.unpaired_pieces > 0 {
        println!("{} pieces are in only one of the runs and are left out", comparison.unpaired_pieces);
    }
    let changed = differences(&before.1.settings, &after.1.settings);
    if !changed.is_empty() {
        println!("settings that differ: {}", changed.iter().map(|d| d.text()).collect::<Vec<_>>().join(", "));
    }
    println!("{LEGEND}");
    println!(
        "a frame is helped if every effect is good, hurt if every effect is bad, mixed if some are each, and \
neutral if the readings changed without changing a verdict counted; a place is its frames"
    );
}

/// The labels of both experts at each frame, for the pieces compared that have two.
fn expert_labels(manifest: &Manifest, comparison: &Comparison) -> ExpertLabels {
    let selected: Vec<_> = manifest
        .pieces
        .iter()
        .filter(|entry| entry.analyses.len() >= 2 && comparison.paired_frames.contains_key(&entry.id))
        .collect();
    let (pieces, _) = load_pieces(manifest, &selected);
    pieces
        .into_iter()
        .filter_map(|piece| {
            let mut analyses = piece.analyses.into_iter().map(|(_, labels)| labels);
            Some((piece.id, [analyses.next()?, analyses.next()?]))
        })
        .collect()
}

/// Reads the scores of the pieces whose places will be printed, for their measure numbers.
fn piece_scores<'a>(manifest: &Manifest, shown: impl Iterator<Item = &'a Place>) -> PieceScores {
    let pieces: BTreeSet<&str> = shown.map(|place| place.piece.as_str()).collect();
    let entries: Vec<_> = manifest.pieces.iter().filter(|entry| pieces.contains(entry.id.as_str())).collect();
    entries
        .par_iter()
        .filter_map(|entry| {
            let path = manifest.root.join(&entry.score);
            let score = read_score(&path).ok()?;
            Some((entry.id.clone(), (path.display().to_string(), score.measures)))
        })
        .collect()
}
