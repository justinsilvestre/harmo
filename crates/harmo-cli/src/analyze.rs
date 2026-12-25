//! The `analyze` and `rules` commands.

pub mod key;
pub mod offered;

use crate::args::Args;
use crate::config::eval_config;
use crate::overrides::load_overrides;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::output::analysis::{AnalysisOutput, SegmentOutput, Status, build_output};
use harmo::output::offers::{JointOfferOutput, OffersOutput};
use harmo::rules::default_rules;
use harmo::rules::sources::SOURCES;
use harmo::score::model::Score;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use harmo_bench::runner::EvalConfig;
use key::status::key_status_line;
use offered::offered_sections;
use std::path::Path;

pub fn run(args: &Args) -> Result<(), String> {
    let path = args.positional(0).ok_or("analyze needs a score path")?;
    let output = analyze_score(args, &read_score(Path::new(path))?)?;
    if args.has("json") {
        println!("{}", serde_json::to_string_pretty(&output).map_err(|e| e.to_string())?);
        return Ok(());
    }
    for segment in &output.segments {
        println!("{}", segment_line(segment));
        if let Some(line) =
            segment.key_status.as_ref().and_then(|status| key_status_line(status, &segment.reading.key))
        {
            println!("            {line}");
        }
    }
    println!();
    for line in offered_sections(&output) {
        println!("{line}");
    }
    Ok(())
}

/// Analyzes a score with the offer settings given on the command line and returns the analysis document.
pub fn analyze_score(args: &Args, score: &Score) -> Result<AnalysisOutput, String> {
    Ok(search_score(args, score)?.output(score))
}

/// The search of a score, with the rules and settings it ran under.
pub struct ScoreSearch {
    pub slices: Vec<Slice>,
    pub analysis: Analysis,
    pub rules: RuleSet,
    pub config: EvalConfig,
}

impl ScoreSearch {
    /// Returns the analysis document of the searched score.
    pub fn output(&self, score: &Score) -> AnalysisOutput {
        build_output(score, &self.slices, &self.analysis, &self.rules, &self.config.offers)
    }
}

/// Searches a score with the offer settings given on the command line.
pub fn search_score(args: &Args, score: &Score) -> Result<ScoreSearch, String> {
    search_score_with(args, score, |_| {})
}

/// Searches a score as `search_score` does, with the settings changed by `adjust`.
pub fn search_score_with(
    args: &Args,
    score: &Score,
    adjust: impl FnOnce(&mut EvalConfig),
) -> Result<ScoreSearch, String> {
    let rules = RuleSet::new(default_rules(), &load_overrides(args)?)?;
    let mut config = eval_config(args)?;
    adjust(&mut config);
    let slices = slice_score(score);
    let analysis = analyze(&slices, &rules, &config.offers.engine);
    Ok(ScoreSearch { slices, analysis, rules, config })
}

/// Formats a span with a `?` when it is interpretive, then up to three other readings offered for it at the
/// time and, where they differ, those offered once settled.
fn segment_line(segment: &SegmentOutput) -> String {
    let marker = if segment.status == Status::Interpretive { "?" } else { " " };
    let (now, settled) = (others(segment, &segment.offered), others(segment, &segment.settled));
    let settled = if same_readings(&segment.settled, &segment.offered) {
        String::new()
    } else {
        let listed = if settled.is_empty() { "none".to_string() } else { settled.join(", ") };
        format!("{}once settled: {listed}", if now.is_empty() { "" } else { "; " })
    };
    format!(
        "m{:<5} {:>7.2}  {:<4} {:<10}{marker} {}{settled}",
        segment.measure,
        segment.start,
        segment.reading.key,
        segment.reading.figure,
        now.join(", ")
    )
}

/// Reports whether two lists offer the same readings in the same order.
fn same_readings(a: &OffersOutput, b: &OffersOutput) -> bool {
    a.joint.len() == b.joint.len() && a.joint.iter().zip(&b.joint).all(|(x, y)| x.reading == y.reading)
}

/// Describes up to three readings offered for a span other than its own reading.
fn others(segment: &SegmentOutput, offered: &OffersOutput) -> Vec<String> {
    let others = offered.joint.iter().filter(|offer| offer.reading != segment.reading);
    let describe = |o: &JointOfferOutput| {
        let added = match (o.heard_at_beat, o.named_by_evidence) {
            (true, _) => " (at the beat)",
            (_, true) => " (named by the notes)",
            _ => "",
        };
        format!("{}: {}{added}", o.reading.key, o.reading.figure)
    };
    others.take(3).map(describe).collect()
}

pub fn print_rules() {
    for rule in default_rules() {
        let hooks = rule.hook_kinds().join(", ");
        println!("{} [{:?}, {hooks}]", rule.id, rule.topic);
        println!("    {}", rule.summary);
        for citation in rule.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
        for param in rule.params {
            println!("    param {}.{} = {} {}", rule.id, param.name, param.default, param.unit);
            println!("        {}", param.provenance);
        }
    }
    println!("\nmemory (what the rules read of the music heard so far):");
    for kind in harmo::memory::KINDS {
        println!("{}", kind.id);
        println!("    {}", kind.summary);
        for citation in kind.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
        for param in kind.params {
            println!("    param {}.{} = {} {}", kind.id, param.name, param.default, param.unit);
            println!("        {}", param.provenance);
        }
    }
    for reader in harmo::readers::READERS {
        let topic = reader.topic.to_lowercase();
        println!("\n{topic} reader (reads {}):", reader.reads);
        for rule in reader.rules {
            println!("{}", rule.id);
            println!("    {}", rule.summary);
            for citation in rule.citations {
                println!("    - {} {}", citation.source, citation.locator);
            }
        }
    }
    println!("\noffer rules (add readings to those the states hold; a setting of 0 switches one off):");
    for rule in harmo::offers::offer::OFFER_RULES {
        println!("{}", rule.id);
        println!("    {}", rule.summary);
        for citation in rule.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
        println!("    {}", rule.provenance);
    }
    println!(
        "\norder comparisons (put the readings offered in order; the first that tells two apart decides):"
    );
    for comparison in harmo::offers::order::COMPARISONS {
        println!("{}", comparison.id);
        println!("    {}", comparison.summary);
        for citation in comparison.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
        println!("    {}", comparison.provenance);
    }
    println!("\nremovals (shorten the list of the readings offered, once they are in order):");
    for removal in
        [&harmo::offers::order::cost::TOO_COSTLY, &harmo::offers::offered::left_behind::LEFT_BEHIND]
    {
        println!("{}", removal.id);
        println!("    {}", removal.summary);
        for citation in removal.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
        println!("    {}", removal.provenance);
    }
    println!(
        "\npreferences (tell the readings preferred from those only possible, by the first that holds):"
    );
    for rule in harmo::offers::preferred::rules::PREFERENCE_RULES {
        println!("{}", rule.id);
        println!("    {}", rule.summary);
        for citation in rule.citations {
            println!("    - {} {}", citation.source, citation.locator);
        }
    }
    println!("\nsources:");
    for source in SOURCES {
        println!("  {}: {}", source.id, source.reference);
    }
}
