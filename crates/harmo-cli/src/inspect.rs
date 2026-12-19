//! The `inspect` command: prints a piece's ground truth beside the readings the engine offers there.

use crate::args::Args;
use harmo::engine::path::settled_segments;
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::pitch::tpc_name;
use harmo::rules::default_rules;
use harmo::score::frames::FRAME;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::measure_at;
use harmo::theory::label::Label;
use harmo_bench::groundtruth::load_labels;
use harmo_bench::manifest::Manifest;
use harmo_bench::practical::Category;
use harmo_bench::practical::tally::{OfferedVerdict, PieceExperts};
use harmo_bench::runner::{EvalConfig, load_pieces_with, top_frames};
use std::path::Path;

/// Prints, for each label of the chosen analysis, the reading ranked first at the end, marked `≠` where it is not
/// exactly the label, and after `|` the best verdict among the readings offered two bars on (`config.settled_lag`),
/// as the checks judge them against any of the piece's experts, followed by the readings offered after the first.
pub fn run(args: &Args, overrides: &Overrides, config: &EvalConfig) -> Result<(), String> {
    let query = args.positional(0).ok_or("inspect needs a piece id (or part of one)")?;
    let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")))?;
    let entry = manifest.pieces.iter().find(|p| p.id.contains(query)).ok_or("no piece matches")?;
    let analyst = args.value("analyst").unwrap_or("main");
    let truth_path = entry.analyses.get(analyst).ok_or("no such analyst for this piece")?;
    let score = read_score(&manifest.root.join(&entry.score))?;
    let truth = load_labels(&manifest.root.join(truth_path), &score)?;
    let (mut pieces, errors) = load_pieces_with(&manifest, &[entry], config.offers.engine.reckoning);
    let piece = pieces.pop().ok_or_else(|| format!("cannot load {}: {errors:?}", entry.id))?;
    let rules = RuleSet::new(default_rules(), overrides)?;
    let analysis = analyze(&piece.slices, &rules, &config.offers.engine);
    let ranked_first = settled_segments(&analysis, &piece.slices);
    let frames = top_frames(&analysis, &piece).len();
    let settled = config.settled();
    let offers = harmo_bench::slice_offers::offers_by_frame(&analysis, &piece.slices, frames, &settled);
    let verdicts = PieceExperts::new(&piece, config).offered_verdicts(&offers);
    let offered: Vec<Vec<_>> = offers.iter().map(|at| at.iter().map(|o| o.label).collect()).collect();
    println!(
        "{} ({analyst} vs the reading ranked first at the end | the readings offered two bars on)",
        entry.id
    );
    for (time, label) in &truth {
        let first = ranked_first.iter().rev().find(|s| s.start <= time + 1e-6).map(|s| s.label);
        let measure = &score.measures[measure_at(&score.measures, *time)];
        let frame = ((time / FRAME).round() as usize).min(frames.saturating_sub(1));
        let differs = match (label, first) {
            (Some(a), Some(b)) if *a == b => "  ",
            (Some(_), Some(_)) => "≠ ",
            _ => "? ",
        };
        let others =
            offered.get(frame).map(|o| o.iter().skip(1).map(|l| describe(Some(l))).collect::<Vec<_>>());
        println!(
            "m{:<5} {:>8.2} {differs}{:<28} {:<28} | {} {}",
            measure.number,
            time,
            describe(label.as_ref()),
            describe(first.as_ref()),
            mark(verdicts.get(frame).map(Vec::as_slice)),
            others.map(|o| o.join(", ")).unwrap_or_default(),
        );
    }
    Ok(())
}

/// Marks a moment by the best verdict among the readings offered there, as the viewer marks a difference:
/// nothing for right, `≈` written differently, `~` defensible, `≁` a tendency, `≠` unexplained and `?` where
/// nothing is judged.
fn mark(verdicts: Option<&[OfferedVerdict]>) -> &'static str {
    match verdicts.and_then(|v| v.iter().map(|v| v.kind.category()).min()) {
        Some(Category::Right) => " ",
        Some(Category::Rewritten) => "≈",
        Some(Category::Defensible) => "~",
        Some(Category::Tendency) => "≁",
        Some(Category::Unexplained) => "≠",
        None => "?",
    }
}

fn describe(label: Option<&Label>) -> String {
    match label {
        Some(l) => format!("{}: {} [{}{}]", l.key.name(), l.figure(), tpc_name(l.root), l.quality.label()),
        None => "-".into(),
    }
}
