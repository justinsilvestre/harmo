//! `harmo invariance`: measures how much of the music is offered other readings when a piece is moved to another key, cut
//! off halfway or written in notes half as long, none of which should change what a listener hears (`harmo_bench::invariance`).

use crate::args::Args;
use crate::config::eval_config;
use crate::corpus::{expand_sets, manifest, select};
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::rules::default_rules;
use harmo::score::model::Offset;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::measure_at;
use harmo_bench::invariance::{CHANGES, Change, Comparison, compared_with, offered_moments};
use rayon::prelude::*;
use serde::Serialize;
use std::path::Path;

/// The set checked unless `--set` names others: a hundred pieces of `tune`, drawn from every collection.
const DEFAULT_SET: &str = "tune-order100";

/// The most pieces listed under a check.
const LISTED: usize = 10;

/// How a piece fares under one change.
#[derive(Serialize)]
struct Outcome {
    piece: String,
    check: &'static str,
    #[serde(flatten)]
    comparison: Comparison,
    /// The measure where the first moment offered other readings begins.
    first_measure: Option<String>,
}

pub fn run(args: &Args) -> Result<(), String> {
    let checks = checks(args)?;
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let config = eval_config(args)?.offers;
    let manifest = manifest(args)?;
    let pieces = select(args, &manifest, &expand_sets(&args.values("set"), &[DEFAULT_SET]))?;
    if pieces.is_empty() {
        return Err("no piece to check".to_string());
    }
    let of_piece = |(id, path): (&String, &Path)| -> Result<Vec<Outcome>, String> {
        let score = read_score(path).map_err(|error| format!("{id}: {error}"))?;
        let written = offered_moments(&score, &rules, &config);
        let measure = |time: Offset| score.measures[measure_at(&score.measures, time)].number.clone();
        let outcome = |&check: &Change| {
            let comparison = compared_with(&written, &score, check, (&rules, &config));
            let first_measure = comparison.first_difference.as_ref().map(|first| measure(first.start));
            Outcome { piece: id.clone(), check: check.name(), comparison, first_measure }
        };
        Ok(checks.iter().map(outcome).collect())
    };
    let outcomes: Vec<Vec<Outcome>> = pieces
        .par_iter()
        .map(|piece| of_piece((&piece.id, &manifest.root.join(&piece.score))))
        .collect::<Result<_, String>>()?;
    let outcomes: Vec<Outcome> = outcomes.into_iter().flatten().collect();
    checks.iter().for_each(|&check| print_check(check, &outcomes));
    if let Some(path) = args.value("out") {
        let text = serde_json::to_string_pretty(&outcomes).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| format!("{path}: {e}"))?;
    }
    Ok(())
}

/// Reads the checks that `--check` names, or every check.
fn checks(args: &Args) -> Result<Vec<Change>, String> {
    let named = |name: &String| {
        let found = CHANGES.into_iter().find(|change| change.name() == name);
        found.ok_or(format!("--check: no check named {name}; use transpose, cut or halve"))
    };
    let names = args.values("check");
    if names.is_empty() { Ok(CHANGES.to_vec()) } else { names.iter().map(named).collect() }
}

/// Prints how much of the music a change gives other readings, with the pieces it changes most.
fn print_check(check: Change, outcomes: &[Outcome]) {
    let mut of_check: Vec<&Outcome> = outcomes.iter().filter(|o| o.check == check.name()).collect();
    let total = |value: fn(&Comparison) -> f64| of_check.iter().map(|o| value(&o.comparison)).sum::<f64>();
    let compared = total(|c| c.compared).max(f64::MIN_POSITIVE);
    let share = |value: fn(&Comparison) -> f64| 100.0 * total(value) / compared;
    let changed = of_check.iter().filter(|o| o.comparison.differs > 0.0).count();
    println!("{}: {}", check.name(), described(check));
    println!(
        "  other readings offered in {:.2}% of the music, in {changed} of {} pieces",
        share(|c| c.differs),
        of_check.len()
    );
    println!("  the same readings in another order in {:.2}%", share(|c| c.reordered));
    println!(
        "  readings offered a moment only as written {:.3}, only once changed {:.3}",
        total(|c| c.lost) / compared,
        total(|c| c.gained) / compared
    );
    let differs = |o: &Outcome| o.comparison.differs / o.comparison.compared.max(f64::MIN_POSITIVE);
    of_check.sort_by(|a, b| differs(b).total_cmp(&differs(a)));
    for outcome in of_check.iter().filter(|o| o.comparison.differs > 0.0).take(LISTED) {
        let measure = outcome.first_measure.as_deref().unwrap_or("?");
        let first = outcome.comparison.first_difference.as_ref().map_or(String::new(), |first| {
            let alone =
                |names: &[String]| if names.is_empty() { "none".to_string() } else { names.join(", ") };
            format!("only as written {}; only once changed {}", alone(&first.lost), alone(&first.gained))
        });
        println!("    {:>5.1}% {}, first in m. {measure}: {first}", 100.0 * differs(outcome), outcome.piece);
    }
}

fn described(check: Change) -> &'static str {
    match check {
        Change::Transposed => "the piece a minor third higher or lower",
        Change::CutHalfway => {
            "the piece cut off after half its bars, for the moments whose rules look no further than the cut"
        }
        Change::Halved => "the piece in notes half as long, its metre and the listener's delays halved too",
    }
}
