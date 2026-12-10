//! The `explain` command: the teacher's explanation of the reading of one place in a score, written by the
//! viewer's own wording code, with the rules, their sources and the places in the code behind it on request.

use crate::bench::offer_filter::FILTER_CODE;
use crate::bench::runner::{EvalConfig, OFFER_CODE};
use crate::cli_analyze::{ScoreSearch, search_score, search_score_with};
use crate::cli_args::Args;
use crate::cli_explain_merge::MergeOutput;
use crate::cli_explain_moment::{Moment, MomentOutput, UnofferedOutput};
use crate::engine::model::Category;
use crate::engine::near_copies::NEAR_COPIES_CODE;
use crate::engine::parents::PARENTS_CODE;
use crate::engine::path::settled_segments;
use crate::engine::pruning::PRUNING_CODE;
use crate::engine::search::KeptReading;
use crate::output::analysis::{AnalysisOutput, SegmentOutput};
use crate::output::analysis::{ReadingOutput, reading_output};
use crate::score::musicxml::read_score;
use crate::theory::chord::{Chord, QUALITIES};
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Degree, Key, Mode};
use crate::theory::label::Label;
use serde::Serialize;
use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

/// The viewer's explanation, bundled for Node by `viewer/build.mjs`.
const EXPLAIN_SCRIPT: &str = include_str!("../viewer/dist/harmo-explain.cjs");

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
    /// For an offered reading, the other reading offered at the moment that the explanation argues against:
    /// the next one offered, or else the first one offered at the listener's own delay.
    rival: Option<RivalOutput>,
    sources: bool,
    code: bool,
    decisions: Vec<Decision>,
}

/// Another reading of the moment, with how it compares with the reading ranked first, as for a reading
/// that is not offered.
#[derive(Serialize)]
struct RivalOutput {
    reading: ReadingOutput,
    why: UnofferedOutput,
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
    let early_lag = search.config.offer_lag;
    if args.value("offer-lag").is_none() {
        search.config = search.config.settled();
    }
    let document = search.output(&score);
    let at = search
        .slices
        .iter()
        .rposition(|s| s.start <= time + 1e-6)
        .ok_or_else(|| format!("no music begins by {place}"))?;
    let settled = settled_segments(&search.analysis, &search.slices);
    let segment = settled
        .iter()
        .position(|s| s.slices.0 <= at && at < s.slices.1)
        .ok_or_else(|| format!("no reading covers {place}: the score sounds no notes there"))?;
    let keyed = args.value("reading").map(|name| match name.contains(" in ") {
        true => name.to_string(),
        false => with_key(name, &settled[segment].label),
    });
    let reading = keyed.as_deref();
    let wanted = |label: &Label| match reading {
        Some(name) => is_named(&reading_output(label, Category::Diatonic), name),
        None => *label == settled[segment].label,
    };
    let moment = Moment { search: &search, score: &score, at };
    let offer_lag = search.config.offer_lag;
    let forced_search: RefCell<Option<ScoreSearch>> = RefCell::new(None);
    let forced = |kept: KeptReading| {
        let keeping = |config: &mut EvalConfig| {
            config.engine.kept_reading = Some(kept);
            config.offer_lag = offer_lag;
        };
        let search = search_score_with(args, &score, keeping).ok()?;
        let held = Moment { search: &search, score: &score, at }.held(&wanted);
        *forced_search.borrow_mut() = Some(search);
        held
    };
    let moment_output = moment.output(&settled[segment]);
    let heard_first = &document.segments[segment].reading;
    let is_offered = moment_output.offered.joint.iter().any(|offer| match reading {
        Some(name) => is_named(&offer.reading, name),
        None => offer.reading == *heard_first,
    });
    let early = (early_lag != search.config.offer_lag).then(|| moment.offered_after(early_lag));
    let is_explained = |offered: &ReadingOutput| match reading {
        Some(name) => is_named(offered, name),
        None => offered == heard_first,
    };
    let rival = is_offered.then(|| {
        let offered = moment_output.offered.joint.iter().map(|offer| &offer.reading);
        let other = offered.chain(early.iter().flatten()).find(|r| !is_explained(r))?.clone();
        let name = format!("{} in {}", other.figure, other.key);
        let is_rival = |label: &Label| is_named(&reading_output(label, Category::Diatonic), &name);
        Some(RivalOutput { reading: other, why: moment.unoffered(&is_rival, &|_| None) })
    });
    let request = Request {
        document: &document,
        segment,
        moment: moment_output,
        reading,
        unoffered: (!is_offered).then(|| moment.unoffered(&wanted, &forced)),
        merged: is_offered.then(|| moment.merged_offer(&wanted)).flatten(),
        lags: Lags { offer: search.config.offer_lag, settled: search.config.settled_lag, early: early_lag },
        early,
        rival: rival.flatten(),
        sources: args.has("sources"),
        code: args.has("code"),
        decisions: decisions(&document.segments[segment], &search.config),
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
    Ok(())
}

/// Reports whether a reading is the one named by its figure, or as `FIGURE in KEY`.
fn is_named(reading: &ReadingOutput, name: &str) -> bool {
    reading.figure == name || format!("{} in {}", reading.figure, reading.key) == name
}

/// Names a reading given by its figure alone in the key of the reading ranked first, or in the parallel key
/// where only that key has the figure's chord as one of its own: beside i64 in d, I64 is I64 in D.
fn with_key(figure: &str, first: &Label) -> String {
    let key = first.key;
    let mode = if key.mode == Mode::Major { Mode::Minor } else { Mode::Major };
    let parallel = Key::new(key.tonic, mode);
    let has_own = |key: Key| own_figures(key).any(|own| own == figure);
    let chosen = if !has_own(key) && has_own(parallel) { parallel } else { key };
    format!("{figure} in {}", chosen.name())
}

/// The figures of the chords that belong to a key, in every position.
fn own_figures(key: Key) -> impl Iterator<Item = String> {
    let roots = (1..=7u8)
        .flat_map(move |number| (-1..=1).map(move |alteration| key.tpc_of(Degree { number, alteration })));
    let chords = roots.flat_map(|root| QUALITIES.iter().map(move |&quality| Chord::new(root, quality)));
    chords.filter(move |&chord| is_diatonic(chord, key)).flat_map(move |chord| {
        chord.members().map(move |bass| Label::new(key, None, chord, bass).figure()).collect::<Vec<_>>()
    })
}

/// Reads a place written as MEASURE.BEAT, beats counted in quarter notes from 1, as the start time it names.
fn time_of(score: &crate::score::model::Score, place: &str) -> Result<f64, String> {
    let (measure, beat) = place.split_once('.').unwrap_or((place, "1"));
    let beat: f64 = beat.parse().map_err(|_| format!("cannot read the beat of {place}"))?;
    let bar = score.measures.iter().find(|m| m.number == measure).ok_or(format!("no measure {measure}"))?;
    Ok(bar.start + beat - 1.0)
}

/// The search's decisions outside the rules that bear on what the span offers.
fn decisions(segment: &SegmentOutput, config: &EvalConfig) -> Vec<Decision> {
    let offered = &segment.offered.joint;
    let engine = &config.engine;
    let mut list = vec![
        Decision {
            name: "offer margin",
            detail: format!(
                "readings within {} of the best are offered; here {}",
                config.offer_margin,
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
                config.offer_count,
                offered.len(),
                if offered.len() == config.offer_count { ", so the list is full" } else { "" }
            ),
            code: OFFER_CODE,
        },
        Decision { name: "offer filter", detail: format!("{:?}", config.offer_filter), code: FILTER_CODE },
        Decision {
            name: "parent choice",
            detail: format!(
                "each new reading opens after the best parent, the best parent in another key, \
                 and parents in up to {} chords and {} histories",
                engine.chord_parents, engine.history_parents
            ),
            code: PARENTS_CODE,
        },
        Decision {
            name: "near-copy collapsing",
            detail: if engine.near_copies { "on".to_string() } else { "off".to_string() },
            code: NEAR_COPIES_CODE,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theory::chord::Quality;

    fn d_minor_tonic() -> Label {
        Label::new(Key::parse("D", "minor").unwrap(), None, Chord::new(2, Quality::Minor), 2)
    }

    #[test]
    fn a_figure_named_alone_is_read_in_the_key_of_the_reading_ranked_first() {
        assert_eq!(with_key("iv", &d_minor_tonic()), "iv in d");
    }

    #[test]
    fn a_figure_only_the_parallel_key_has_as_its_own_is_read_in_that_key() {
        assert_eq!(with_key("I64", &d_minor_tonic()), "I64 in D");
    }
}
