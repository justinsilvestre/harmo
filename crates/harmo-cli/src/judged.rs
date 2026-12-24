//! The `judged` command: which readings the blind judges of past rounds found wrong and a saved run of `bench` still
//! offers, by how they differ from the expert's label, so that what they share can be found.

use crate::args::Args;
use crate::config::judging_point;
use crate::corpus::manifest;
use harmo_bench::judgements::still_offered::{AtRun, at_run, count, wrong_by_kind};
use harmo_bench::judgements::{Found, Judgements, ROUNDS};
use harmo_bench::judging_point::JudgingPoint;
use harmo_bench::manifest::ManifestPiece;
use harmo_bench::report::{self, RunRecord};
use harmo_bench::runner::{BenchPiece, load_pieces};
use std::collections::{HashMap, HashSet};
use std::path::Path;

/// The readings printed of each kind when `--limit` is not given.
const DEFAULT_LIMIT: usize = 5;

pub fn run(args: &Args) -> Result<(), String> {
    let path = args.positional(0).unwrap_or("runs/latest.json");
    let run = report::load(Path::new(path))?;
    let manifest = manifest(args)?;
    let ids: HashSet<&str> = run.pieces.iter().map(|piece| piece.id.as_str()).collect();
    let selected: Vec<&ManifestPiece> =
        manifest.pieces.iter().filter(|piece| ids.contains(piece.id.as_str())).collect();
    let (pieces, _) = load_pieces(&manifest, &selected);
    print(args, &pieces, (path, &run))
}

/// Reads the verdicts of the rounds in `--judgements`.
pub fn judgements(args: &Args) -> Result<Judgements, String> {
    Judgements::read(Path::new(args.value("judgements").unwrap_or(ROUNDS)))
}

/// Prints how many of the readings judged the run still offers, then those that every judge found wrong.
pub fn print(args: &Args, pieces: &[BenchPiece], (name, run): (&str, &RunRecord)) -> Result<(), String> {
    let point = judging_point(args);
    if let Some(why) = run.why_not_judged_at(point) {
        return Err(format!("{name} cannot be read: {why}"));
    }
    let judgements = judgements(args)?;
    let (mut found, unknown) = at_run(&judgements, pieces, run, point)?;
    if let Some(text) = args.value("piece") {
        found.retain(|at| at.piece.contains(text));
    }
    if args.has("json") {
        found.iter().for_each(|at| println!("{}", json(at)));
        return Ok(());
    }
    print_counts(&found, unknown, (name, point));
    let manifest = manifest(args)?;
    let scores: HashMap<&str, String> = (manifest.pieces.iter())
        .map(|piece| (piece.id.as_str(), manifest.root.join(&piece.score).display().to_string()))
        .collect();
    let given = if args.command() == Some("judged") { args.number("limit")? } else { None };
    let limit = given.map_or(DEFAULT_LIMIT, |limit| limit as usize);
    let kinds = wrong_by_kind(&found);
    println!("\nWrong by every judge and still offered, by how they differ from the main expert's label:");
    for (kind, readings) in
        kinds.iter().filter(|(kind, _)| args.value("kind").is_none_or(|k| kind.contains(k)))
    {
        println!(
            "\n{} ({})",
            if kind.is_empty() { "no label of the expert's" } else { kind },
            readings.len()
        );
        readings.iter().take(limit).for_each(|at| print_reading(at, &scores));
        if readings.len() > limit {
            println!("  and {} more", readings.len() - limit);
        }
    }
    println!(
        "\nLook for what the readings of a kind share. A verdict is one judge's, on one moment, so it decides nothing alone."
    );
    Ok(())
}

fn print_counts(found: &[AtRun], unknown: usize, (name, point): (&str, JudgingPoint)) {
    println!(
        "\nReadings, chords and keys judged in past rounds, and whether {name} offers them {}:",
        point.name()
    );
    println!("{:<24}{:>10}{:>14}", "", "offered", "not offered");
    let rows = [
        ("wrong by every judge", Found::WrongByAll),
        ("wrong by some", Found::WrongBySome),
        ("wrong by none", Found::WrongByNone),
    ];
    for (name, verdict) in rows {
        let (offered, not_offered) = count(found, verdict);
        println!("{name:<24}{offered:>10}{not_offered:>14}");
    }
    if unknown > 0 {
        println!(
            "({unknown} more were judged at moments that no expert labels, for which a run records nothing)"
        );
    }
}

fn print_reading(at: &AtRun, scores: &HashMap<&str, String>) {
    let judged = at.judged;
    let first = judged.judgements.iter().find(|judgement| judgement.verdict == "wrong");
    let reason = first.map_or("", |judgement| judgement.reason.as_str());
    let count = judged.judgements.len();
    println!("  {}, m. {}: {}, wrong by all {count}: {reason}", at.piece, at.place, judged.named);
    if let (Some(score), Some(offer)) = (scores.get(at.piece), at.offered) {
        let reading = format!("{}: {}", offer.label.key.name(), offer.label.figure());
        println!("    harmo table \"{score}\" {} --reading \"{reading}\"", at.place);
    }
}

fn json(at: &AtRun) -> serde_json::Value {
    let found = match at.judged.found() {
        Found::WrongByAll => "wrong by all",
        Found::WrongBySome => "wrong by some",
        Found::WrongByNone => "wrong by none",
    };
    let mut value = serde_json::to_value(at.judged).expect("a reading judged is plain data");
    let offered = at.offered.map(|offer| format!("{}: {}", offer.label.key.name(), offer.label.figure()));
    value["piece"] = at.piece.into();
    value["place"] = at.place.clone().into();
    value["found"] = found.into();
    value["offered"] = offered.into();
    value["kind"] = at.kind.clone().into();
    value
}
