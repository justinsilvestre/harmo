//! The `explain` command: the teacher's explanation of the reading of one place in a score, written by the
//! viewer's own wording code, with the rules, their sources and the places in the code behind it on request.

pub mod moment;
pub mod trace;

use crate::analyze::{ScoreSearch, search_score};
use crate::args::Args;
use harmo::engine::path::{SegmentReading, segment_covering};
use harmo::offers::config::OfferConfig;
use harmo::offers::main_line::{LineChord, main_line};
use harmo::output::analysis::AnalysisOutput;
use harmo::output::analysis::{ReadingOutput, segment_document};
use harmo::output::beneath::beneath_of;
use harmo::output::key_beneath::keys_beneath_of;
use harmo::output::offers::JointOfferOutput;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use moment::{Moment, MomentOutput};
use serde::Serialize;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};
use trace::Trace;

/// The viewer's explanation, bundled for Node by `viewer/build.mjs`.
const EXPLAIN_SCRIPT: &str = include_str!("../../../viewer/dist/harmo-explain.cjs");

/// What the script receives: the analysis document, the span that holds the moment, the readings offered at
/// the moment, the reading to explain and, when it is not offered there, why not, and what to print.
#[derive(Serialize)]
struct Request<'a> {
    document: &'a AnalysisOutput,
    segment: usize,
    moment: MomentOutput,
    reading: Option<&'a str>,
    /// Why the reading is not offered, as its trace says, where it is not.
    unoffered: Option<String>,
    /// How many quarter notes after the moment the states are held from which the readings offered are read, and how many
    /// the bench waits, with how many pass before the readings can be given.
    lags: Lags,
    /// The readings offered at the listener's own delay, where the readings explained are read later.
    early: Option<Vec<moment::RankedReading>>,
    sources: bool,
    code: bool,
    decisions: Vec<Decision>,
}

#[derive(Serialize)]
struct Lags {
    offer: f64,
    settled: f64,
    early: f64,
    given: f64,
    early_given: f64,
}

/// A decision of the search, outside the rules, that shaped what is offered at the span, with where it is made.
#[derive(Serialize)]
struct Decision {
    name: &'static str,
    detail: String,
    code: &'static str,
}

pub fn run(args: &Args) -> Result<(), String> {
    let usage = "explain needs a score path and a place, as MEASURE.BEAT (such as 15.2)";
    let path = args.positional(0).ok_or(usage)?;
    let place = args.positional(1).ok_or(usage)?;
    let score = read_score(Path::new(path))?;
    let mut search = search_score(args, &score)?;
    let early_lag = search.config.offers.offer_lag;
    if args.value("offer-lag").is_none() {
        search.config.offers = search.config.offers.settled();
    }
    let mut document = search.output(&score);
    let at = slice_at(&score, &search, place)?;
    let (segment, held) = covering_segment(&search, (&score, &mut document), at)
        .ok_or_else(|| format!("no reading covers {place}: the score sounds no notes there"))?;
    let moment = Moment { search: &search, score: &score, at };
    let moment_output = moment.output();
    let first_offered =
        |offer: &JointOfferOutput| format!("{} in {}", offer.reading.figure, offer.reading.key);
    let written = |name: &String| as_written(&as_figure_in_key(name), held.label, &search);
    let mut names: Vec<String> = args.values("reading").iter().map(written).collect();
    if names.is_empty() {
        names.extend(moment_output.offered.joint.first().map(first_offered));
    }
    let reading = names.first().map(String::as_str);
    let heard_first = &document.segments[segment].reading;
    let is_offered = moment_output.offered.joint.iter().any(|offer| match reading {
        Some(name) => is_named(&offer.reading, name),
        None => offer.reading == *heard_first,
    });
    // One trace says both why the reading is not offered and the steps to it, so that the two cannot differ.
    let trace =
        (args.has("trace") || !is_offered).then(|| Trace::of((&score, &search), at, (&names, held.label)));
    let request = Request {
        document: &document,
        segment,
        moment: moment_output,
        reading,
        unoffered: trace
            .as_ref()
            .filter(|_| !is_offered)
            .map(|trace| trace.why_not_offered(args.has("code"))),
        lags: Lags {
            offer: search.config.offers.offer_lag,
            settled: search.config.offers.settled_lag,
            early: early_lag,
            given: moment.given_after(search.config.offers.offer_lag),
            early_given: moment.given_after(early_lag),
        },
        early: (early_lag != search.config.offers.offer_lag).then(|| moment.offered_after(early_lag)),
        sources: args.has("sources"),
        code: args.has("code"),
        decisions: listener_decisions(&search, at),
    };
    let json = serde_json::to_string(&request).map_err(|e| e.to_string())?;
    let script = std::env::temp_dir().join(format!("harmo-explain-{}.cjs", std::process::id()));
    std::fs::write(&script, EXPLAIN_SCRIPT).map_err(|e| e.to_string())?;
    let child = Command::new("node").arg(&script).stdin(Stdio::piped()).stdout(Stdio::inherit()).spawn();
    let mut child = child.map_err(|e| format!("explain needs Node.js on the path: {e}"))?;
    child.stdin.take().expect("stdin is piped").write_all(json.as_bytes()).map_err(|e| e.to_string())?;
    let status = child.wait().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&script);
    if !status.success() {
        return Err("the explanation script failed".to_string());
    }
    print_beneath((&score, &search), at, early_lag);
    if let Some(texture) = &search.analysis.texture {
        let report = harmo::heard::lagged_slice(&search.slices, at, early_lag);
        println!(
            "TEXTURE\nNotes in implied voices at the moment besides those sounding, and notes a turn's end stops:"
        );
        let lines = crate::notes::texture_lines(&score, (&search.slices, at), texture, report);
        lines.iter().for_each(|line| println!("{line}"));
        if lines.is_empty() {
            println!("none");
        }
    }
    if let Some(trace) = trace {
        match args.has("trace") {
            true => trace.print(args.has("code")),
            false => trace.print_sources(),
        }
    }
    Ok(())
}

/// Says which chord goes on beneath the one ranked first at the moment, where that one only decorates it, and which home key
/// beneath the key visited.
fn print_beneath((score, search): (&harmo::score::model::Score, &ScoreSearch), at: usize, offer_lag: f64) {
    let config = OfferConfig { offer_lag, ..search.config.offers.clone() };
    let found = beneath_of(score, (&search.analysis, &search.slices), &config);
    let music = trace::words::Music { score, slices: &search.slices };
    if let Some(found) = found.iter().find(|found| found.covers(at)) {
        println!("THE CHORD BENEATH");
        crate::beneath::lines(found, music).iter().for_each(|line| println!("{line}"));
        println!();
    }
    let keys = keys_beneath_of(score, (&search.analysis, &search.slices), &config);
    if let Some(found) = keys.iter().find(|found| found.covers(at)) {
        println!("THE KEY BENEATH");
        crate::beneath::key_lines(found, at, music).iter().for_each(|line| println!("{line}"));
        println!();
    }
}

/// Returns the span that holds slice `at` and its place among the document's spans: the span of the main line, or, where the
/// line begins after the moment since nothing is offered there, the span of the first interpretation held after the moment's
/// slice, added to the document.
fn covering_segment(
    search: &ScoreSearch,
    (score, document): (&harmo::score::model::Score, &mut AnalysisOutput),
    at: usize,
) -> Option<(usize, SegmentReading)> {
    let line = main_line(&search.analysis, &search.slices, &search.config.offers);
    let covers = |chord: &LineChord| chord.span.slices.0 <= at && at < chord.span.slices.1;
    if let Some(index) = line.iter().position(covers) {
        return Some((index, line[index].span.clone()));
    }
    let first = search.analysis.layers.key.ranking(at)?.first()?;
    let held = segment_covering(&search.analysis, &search.slices, first, at)?;
    let analysis = (&search.analysis, &search.rules);
    let output = segment_document((score, &search.slices), analysis, &search.config.offers, &held);
    document.segments.push(output);
    Some((document.segments.len() - 1, held))
}

/// The decisions of the search that bear on what is offered at the moment: how it holds
/// interpretations, and how it offers the readings of a moment. Neither margin, count nor score has a part in what is
/// held; the readings offered are shortened by their cost once chosen (`offers::order::cost`).
fn listener_decisions(search: &ScoreSearch, at: usize) -> Vec<Decision> {
    let layers = &search.analysis.layers;
    let held_after = |slice: usize| layers.key.ranking(slice).map_or(0, |ranking| ranking.len());
    let until = harmo::heard::lagged_slice(&search.slices, at, search.config.offers.offer_lag);
    vec![
        Decision {
            name: "holding by state",
            detail: format!(
                "after each slice, the interpretations that leave the same listener state are held once, the first \
                 proposed, and the others are kept as its pasts; an interpretation leaves only where a condition \
                 in the notes rules it out (principle 5, decision 31); {} were held after the \
                 moment's slice and {} at the report point",
                held_after(at),
                held_after(until)
            ),
            code: harmo::engine::search::listener::HOLD_CODE,
        },
        Decision {
            name: "offering by state",
            detail: "every reading of the moment that a state held at its slice gives it, on a way the music went \
                     on to a state held at the report point, is offered where the notes bear it out and its key is \
                     in play, each open question answered both ways, ranked by the comparisons (offers::order); readings \
                     that none tells apart share a rank, and are listed within it in the order in which the states were \
                     stored, which expresses no preference (decisions 24, 31, 32); then those that cost more to believe \
                     than the cheapest by more than a change of key are left out (offers::order::cost)"
                .to_string(),
            code: harmo::offers::offered::by_states::BY_STATES_CODE,
        },
    ]
}

/// Returns a reading named as the bench and its samples write it, `KEY: FIGURE`, as `FIGURE in KEY`; any other
/// name as it is.
fn as_figure_in_key(name: &str) -> String {
    match name.split_once(": ") {
        Some((key, figure)) => format!("{figure} in {key}"),
        None => name.to_string(),
    }
}

/// Returns a reading named as `explain` writes it, whatever way its key is spelled, "I64 in E-" as "I64 in Eb", or a name
/// that the vocabulary writes no reading for as it is.
fn as_written(name: &str, default: Label, search: &ScoreSearch) -> String {
    let label = trace::label_named(name, default, search);
    label.map_or(name.to_string(), |label| format!("{} in {}", label.figure(), label.key.name()))
}

/// Reports whether a reading is the one named by its figure, or as `FIGURE in KEY`.
fn is_named(reading: &ReadingOutput, name: &str) -> bool {
    reading.figure == name || format!("{} in {}", reading.figure, reading.key) == name
}

/// Returns the slice that holds a place written as MEASURE.BEAT.
pub fn slice_at(
    score: &harmo::score::model::Score,
    search: &ScoreSearch,
    place: &str,
) -> Result<usize, String> {
    let time = time_of(score, place)?;
    let at = search.slices.iter().rposition(|s| s.start <= time + 1e-6);
    at.ok_or_else(|| format!("no music begins by {place}"))
}

/// Reads a place written as MEASURE.BEAT, beats counted in quarter notes from 1, as the start time it names.
fn time_of(score: &harmo::score::model::Score, place: &str) -> Result<f64, String> {
    let (measure, beat) = place.split_once('.').unwrap_or((place, "1"));
    let beat: f64 = beat.parse().map_err(|_| format!("cannot read the beat of {place}"))?;
    let bar = score.measures.iter().find(|m| m.number == measure).ok_or(format!("no measure {measure}"))?;
    Ok(bar.start + beat - 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reading_named_with_its_flat_as_a_minus_sign_is_the_one_offered_with_a_b() {
        let score = read_score(Path::new("../../tests/fixtures/cadence.musicxml")).unwrap();
        let search = search_score(&Args::parse(std::iter::empty()), &score).unwrap();
        let default = main_line(&search.analysis, &search.slices, &search.config.offers)[0].span.label;
        assert_eq!(as_written("I64 in E-", default, &search), "I64 in Eb");
    }
}
