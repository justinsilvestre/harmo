//! The `explain` command: the teacher's explanation of the reading of one place in a score, written by the
//! viewer's own wording code, with the rules, their sources and the places in the code behind it on request.

pub mod merge;
pub mod moment;
pub mod path;
pub mod trace;
pub mod unheld;

use crate::analyze::{ScoreSearch, search_score, search_score_with};
use crate::args::Args;
use harmo::engine::parents::PARENTS_CODE;
use harmo::engine::path::{SegmentReading, segment_covering, settled_segments};
use harmo::engine::search::KeptReading;
use harmo::engine::search::pruning::PRUNING_CODE;
use harmo::offers::offer::filter::FILTER_CODE;
use harmo::offers::offered::holders::OFFER_CODE;
use harmo::output::analysis::{AnalysisOutput, SegmentOutput};
use harmo::output::analysis::{ReadingOutput, reading_output, segment_document};
use harmo::output::offers::JointOfferOutput;
use harmo::score::musicxml::read_score;
use harmo::theory::label::Label;
use harmo_bench::runner::EvalConfig;
use merge::MergeOutput;
use moment::{Moment, MomentOutput, UnofferedOutput};
use serde::Serialize;
use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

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
    unoffered: Option<UnofferedOutput>,
    /// For a reading offered from a hearing merged away where a new chord began since the moment, how that
    /// new chord followed another interpretation.
    merged: Option<MergeOutput>,
    /// How many quarter notes after the moment the readings offered are read, and how many the bench waits.
    lags: Lags,
    /// The readings offered at the listener's own delay, where the readings explained are read later.
    early: Option<Vec<ReadingOutput>>,
    sources: bool,
    code: bool,
    decisions: Vec<Decision>,
}

#[derive(Serialize)]
struct Lags {
    offer: f64,
    settled: f64,
    early: f64,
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
    let time = time_of(&score, place)?;
    let mut search = search_score(args, &score)?;
    let early_lag = search.config.offers.offer_lag;
    if args.value("offer-lag").is_none() {
        search.config = search.config.settled();
    }
    let mut document = search.output(&score);
    let at = search
        .slices
        .iter()
        .rposition(|s| s.start <= time + 1e-6)
        .ok_or_else(|| format!("no music begins by {place}"))?;
    let (segment, held) = covering_segment(&search, (&score, &mut document), at)
        .ok_or_else(|| format!("no reading covers {place}: the score sounds no notes there"))?;
    let moment = Moment { search: &search, score: &score, at };
    let moment_output = moment.output(&held);
    let by_states = search.config.offers.offer_by_states && search.config.offers.engine.listener_state;
    let first_offered =
        |offer: &JointOfferOutput| format!("{} in {}", offer.reading.figure, offer.reading.key);
    let named = args.value("reading").map(as_figure_in_key).or_else(|| match by_states {
        true => moment_output.offered.joint.first().map(first_offered),
        false => None,
    });
    let reading = named.as_deref();
    let wanted = |label: &Label| match reading {
        Some(name) => is_named(&reading_output(label, harmo::engine::model::Category::Diatonic), name),
        None => *label == held.label,
    };
    let offer_lag = search.config.offers.offer_lag;
    let forced_search: RefCell<Option<ScoreSearch>> = RefCell::new(None);
    let forced = |kept: KeptReading| {
        let keeping = |config: &mut EvalConfig| {
            config.offers.engine.kept_reading = Some(kept);
            config.offers.offer_lag = offer_lag;
        };
        let search = search_score_with(args, &score, keeping).ok()?;
        let held = Moment { search: &search, score: &score, at }.held(&wanted);
        *forced_search.borrow_mut() = Some(search);
        held
    };
    let heard_first = &document.segments[segment].reading;
    let is_offered = moment_output.offered.joint.iter().any(|offer| match reading {
        Some(name) => is_named(&offer.reading, name),
        None => offer.reading == *heard_first,
    });
    let request = Request {
        document: &document,
        segment,
        moment: moment_output,
        reading,
        unoffered: (!is_offered).then(|| moment.unoffered(&wanted, &forced)),
        merged: is_offered.then(|| moment.merged_offer(&wanted)).flatten(),
        lags: Lags {
            offer: search.config.offers.offer_lag,
            settled: search.config.offers.settled_lag,
            early: early_lag,
        },
        early: (early_lag != search.config.offers.offer_lag).then(|| moment.offered_after(early_lag)),
        sources: args.has("sources"),
        code: args.has("code"),
        decisions: match by_states {
            true => listener_decisions(&search, at),
            false => decisions(&document.segments[segment], &search.config),
        },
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
    if args.has("path") {
        let kept = forced_search.borrow();
        let report = moment.path_report(&wanted).map(|lines| (lines, false)).or_else(|| {
            let search = kept.as_ref()?;
            Some((Moment { search, score: &score, at }.path_report(&wanted)?, true))
        });
        match report {
            Some((lines, is_forced)) => {
                if is_forced {
                    println!("(from a search that keeps the best interpretation holding the reading)");
                }
                lines.iter().for_each(|line| println!("{line}"));
            }
            None => println!(
                "PATH\nNo interpretation holds the reading between the moment and when the readings are offered."
            ),
        }
    }
    if args.has("trace") {
        let mut names: Vec<String> =
            args.values("reading").iter().map(|name| as_figure_in_key(name)).collect();
        if names.is_empty() {
            names.extend(reading.map(String::from));
        }
        trace::print(args, (&score, &search), at, (&names, held.label));
    }
    Ok(())
}

/// Returns the span that holds slice `at` and its place among the document's spans: the span of the reading ranked
/// first at the end, or, where that interpretation began after the moment, as the listener engine's may after every
/// interpretation held was ruled out, the span of the first interpretation held after the moment's slice, added to the
/// document.
fn covering_segment(
    search: &ScoreSearch,
    (score, document): (&harmo::score::model::Score, &mut AnalysisOutput),
    at: usize,
) -> Option<(usize, SegmentReading)> {
    let settled = settled_segments(&search.analysis, &search.slices);
    if let Some(index) = settled.iter().position(|s| s.slices.0 <= at && at < s.slices.1) {
        return Some((index, settled[index].clone()));
    }
    let first = search.analysis.layers.key.ranking(at)?.first()?;
    let held = segment_covering(&search.analysis, &search.slices, first, at)?;
    let analysis = (&search.analysis, &search.rules);
    let output = segment_document((score, &search.slices), analysis, &search.config.offers, &held);
    document.segments.push(output);
    Some((document.segments.len() - 1, held))
}

/// The decisions of the search that holds a listener state that bear on what is offered at the moment: how it holds
/// interpretations, and how it offers the readings of a moment. Neither margin, count nor score has a part in them.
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
                 in the notes rules it out, never by score (principle 5, decision 31); {} were held after the \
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
                     in play, each open question answered both ways; no margin, count or score decides what is \
                     offered or its order (decisions 24, 31)"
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

/// Reports whether a reading is the one named by its figure, or as `FIGURE in KEY`.
fn is_named(reading: &ReadingOutput, name: &str) -> bool {
    reading.figure == name || format!("{} in {}", reading.figure, reading.key) == name
}

/// Reads a place written as MEASURE.BEAT, beats counted in quarter notes from 1, as the start time it names.
fn time_of(score: &harmo::score::model::Score, place: &str) -> Result<f64, String> {
    let (measure, beat) = place.split_once('.').unwrap_or((place, "1"));
    let beat: f64 = beat.parse().map_err(|_| format!("cannot read the beat of {place}"))?;
    let bar = score.measures.iter().find(|m| m.number == measure).ok_or(format!("no measure {measure}"))?;
    Ok(bar.start + beat - 1.0)
}

/// The search's decisions outside the rules that bear on what the span offers.
fn decisions(segment: &SegmentOutput, config: &EvalConfig) -> Vec<Decision> {
    let offered = &segment.offered.joint;
    let engine = &config.offers.engine;
    let mut list = vec![
        Decision {
            name: "offer margin",
            detail: format!(
                "readings whose chord the notes support are offered, those within {} of the best on the notes of \
                 their segment so far, and all within it where the notes state no chord; here {}",
                config.offers.offer_margin,
                offered
                    .iter()
                    .map(|o| format!("{} in {} {:.2}", o.reading.figure, o.reading.key, o.score_gap))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            code: OFFER_CODE,
        },
        Decision {
            name: "offer count",
            detail: format!(
                "at most {} readings are offered; here {}{}",
                config.offers.offer_count,
                offered.len(),
                if offered.len() == config.offers.offer_count { ", so the list is full" } else { "" }
            ),
            code: OFFER_CODE,
        },
        Decision {
            name: "offer filter",
            detail: format!("{:?}", config.offers.offer_filter),
            code: FILTER_CODE,
        },
        Decision {
            name: "parent choice",
            detail: format!(
                "each new reading opens after the best parent, the best parent in another key, \
                 and the best parents that hear where the key area began otherwise, within {} of the best, \
                 or hear sevenths otherwise, within {}",
                engine.hearing_parent_margin, engine.seventh_parent_margin
            ),
            code: PARENTS_CODE,
        },
    ];
    for alternative in &segment.pruned_alternatives {
        let left = alternative.rank_history.iter().rev().find_map(|change| change.left_beam.as_ref());
        list.push(Decision {
            name: "pruning",
            detail: format!(
                "{} in {} left the beam{}",
                alternative.reading.figure,
                alternative.reading.key,
                left.map(|d| format!(": {}", serde_json::to_string(d).unwrap_or_default()))
                    .unwrap_or_default()
            ),
            code: PRUNING_CODE,
        });
    }
    list
}
