//! Setup shared by the end-to-end tests: the fixtures analyzed with default settings, and readers of their documents.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::{Analysis, analyze};
use harmo::offers::config::OfferConfig;
use harmo::output::analysis::{AnalysisOutput, build_output};
use harmo::rules::default_rules;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::{Slice, slice_score};
use serde_json::Value;
use std::path::PathBuf;

/// The path of the fixture score `name`, such as "cadence".
pub fn fixture_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!("../../tests/fixtures/{name}.musicxml"))
}

/// A fixture analyzed under some settings, with its document.
pub struct Analyzed {
    pub slices: Vec<Slice>,
    pub analysis: Analysis,
    pub output: AnalysisOutput,
    pub config: OfferConfig,
}

/// Analyzes the fixture `name` under `config` with the default rules.
pub fn analyze_fixture_with(name: &str, config: OfferConfig) -> Analyzed {
    let score = read_score(&fixture_path(name)).unwrap();
    let slices = slice_score(&score);
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(&slices, &rules, &config.engine);
    let output = build_output(&score, &slices, &analysis, &rules, &config);
    Analyzed { slices, analysis, output, config }
}

/// Analyzes the fixture `name` with the default rules and settings.
pub fn analyze_fixture(name: &str) -> Analyzed {
    analyze_fixture_with(name, OfferConfig::default())
}

/// The analysis document of the fixture `name` as JSON.
pub fn fixture_document(name: &str) -> Value {
    serde_json::to_value(analyze_fixture(name).output).unwrap()
}

pub fn list<'a>(value: &'a Value, key: &str) -> &'a Vec<Value> {
    value[key].as_array().unwrap()
}

/// Rebuilds the segments of the reading held after the slice `at` from the moments up to it: at each moment, the
/// segments held so far that begin before the first one listed, then those listed.
pub fn segments_held_after(document: &Value, at: usize) -> Vec<Value> {
    let mut held: Vec<Value> = Vec::new();
    for moment in &list(document, "moments")[..=at] {
        let listed = list(moment, "segments");
        let first_start = listed.first().map_or(f64::INFINITY, |segment| segment["start"].as_f64().unwrap());
        held.retain(|segment| segment["start"].as_f64().unwrap() < first_start);
        held.extend(listed.iter().cloned());
    }
    held
}

/// The events of a section of the document (such as "cadences") that are still held at its last moment.
pub fn held_at_last_moment<'a>(document: &'a Value, section: &str) -> Vec<&'a Value> {
    let last = list(document, "slices").len() as u64 - 1;
    let is_held_last = |event: &&Value| list(event, "moments").last().unwrap()[1] == last;
    list(&document[section], "held").iter().filter(is_held_last).collect()
}
