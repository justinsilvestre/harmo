//! The `inspect` command: prints a piece's ground truth beside the readings the engine offers there.

use crate::args::Args;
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
use harmo_bench::runner::{EvalConfig, load_pieces, top_frames};
use std::path::Path;

/// Prints, for each label of the chosen analysis, the first of the readings offered at `config.judged_at`, marked `≠`
/// where it is not exactly the label, and after `|` the best verdict among all the readings offered, as the checks judge
/// them against any of the piece's experts, followed by the readings offered after the first.
pub fn run(args: &Args, overrides: &Overrides, config: &EvalConfig) -> Result<(), String> {
    let query = args.positional(0).ok_or("inspect needs a piece id (or part of one)")?;
    let manifest = Manifest::load(Path::new(args.value("data").unwrap_or("data")))?;
    let entry = manifest.pieces.iter().find(|p| p.id.contains(query)).ok_or("no piece matches")?;
    let analyst = args.value("analyst").unwrap_or("main");
    let truth_path = entry.analyses.get(analyst).ok_or("no such analyst for this piece")?;
    let score = read_score(&manifest.root.join(&entry.score))?;
    let truth = load_labels(&manifest.root.join(truth_path), &score)?;
    let (mut pieces, errors) = load_pieces(&manifest, &[entry]);
    let piece = pieces.pop().ok_or_else(|| format!("cannot load {}: {errors:?}", entry.id))?;
    let rules = RuleSet::new(default_rules(), overrides)?;
    let analysis = analyze(&piece.slices, &rules, &config.offers.engine);
    let frames = top_frames(&analysis, &piece).len();
    let judged = config.judged();
    let offers = harmo_bench::slice_offers::offers_by_frame(&analysis, &piece, frames, &judged);
    let verdicts = PieceExperts::new(&piece, config).offered_verdicts(&offers);
    let offered: Vec<Vec<_>> = offers.iter().map(|at| at.iter().map(|o| o.label).collect()).collect();
    println!(
        "{} ({analyst} vs the reading listed first | the other readings offered, judged {})",
        entry.id,
        config.judged_at.text(config.offers.settled_lag)
    );
    for (time, label) in &truth {
        let measure = &score.measures[measure_at(&score.measures, *time)];
        let frame = ((time / FRAME).round() as usize).min(frames.saturating_sub(1));
        let offered = offered.get(frame).map_or(&[][..], Vec::as_slice);
        let (first, others) = written(offered);
        let differs = match (label, offered.first()) {
            (Some(a), Some(b)) if a == b => "  ",
            (Some(_), Some(_)) => "≠ ",
            _ => "? ",
        };
        println!(
            "m{:<5} {:>8.2} {differs}{:<28} {:<28} | {} {}",
            measure.number,
            time,
            describe(label.as_ref()),
            first,
            mark(verdicts.get(frame).map(Vec::as_slice)),
            others,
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

/// Writes the readings offered at a moment: the one listed first, and the others after it.
fn written(offered: &[Label]) -> (String, String) {
    let others: Vec<String> = offered.iter().skip(1).map(|label| describe(Some(label))).collect();
    (describe(offered.first()), others.join(", "))
}

fn describe(label: Option<&Label>) -> String {
    match label {
        Some(l) => format!("{}: {} [{}{}]", l.key.name(), l.figure(), tpc_name(l.root), l.quality.label()),
        None => "-".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harmo::theory::chord::{Chord, Quality};
    use harmo::theory::key::{Key, Mode};

    #[test]
    fn every_reading_offered_is_written_the_one_listed_first_apart() {
        let triad = |root| Label::new(Key::new(0, Mode::Major), None, Chord::new(root, Quality::Major), root);
        let (first, others) = written(&[triad(0), triad(1), triad(-1)]);
        assert_eq!((first.as_str(), others.as_str()), ("C: I [CM]", "C: V [GM], C: IV [FM]"));
    }
}
