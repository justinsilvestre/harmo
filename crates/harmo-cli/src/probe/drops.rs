//! `harmo probe-drops --targets FILE`: for each moment listed, with the reading wanted there, what the search that
//! holds a listener state did with that reading, from the moment to when the readings offered are judged (see
//! `harmo::engine::search::listener::watch`), and where it stands among what the offering draws on then.
//!
//! Each line of FILE is `PIECE<TAB>FRAME<TAB>READING`, the reading written as the run files' `offered_lists` write
//! it, such as `D: I6|- D M 1`, and an optional fourth field `key`, to match loosely any reading in the reading's
//! key rather than the same chord in it. Pieces run one at a time.

use super::{Setup, print_json_lines, setup};
use crate::args::Args;
use harmo::engine::search::analyze;
use harmo::engine::search::listener::watch::{self, SliceSeen, Target};
use harmo::heard::{Heard, lagged_slice};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_sourced;
use harmo::rules::default_rules;
use harmo::score::frames::frame_slices;
use harmo::theory::label::Label;
use harmo_bench::offered::lists::{parse_reading, reading_text};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Serialize)]
struct Seen {
    slice: usize,
    time: f64,
    exact: BTreeMap<String, usize>,
    loose: BTreeMap<String, usize>,
    merged_deficit: Option<f32>,
    opening_merged_deficit: Option<f32>,
    held_rank: Option<usize>,
    held: usize,
    openings: Vec<(String, usize, BTreeMap<String, usize>)>,
}

#[derive(Serialize)]
struct Report {
    piece: String,
    frame: usize,
    place: String,
    reading: String,
    /// Whether the notes around the frame state no chord.
    thin: bool,
    at: usize,
    until: usize,
    offered: Vec<(String, &'static str, f32)>,
    /// Place and gap below the best of the best hypothesis in the beam holding the reading exactly, then loosely.
    beam_exact: Option<(usize, f32)>,
    beam_loose: Option<(usize, f32, String)>,
    /// Gap below the best of the best merged past in the pool holding the reading exactly, after the pasts the notes
    /// do not bear out are left out, then before.
    past_exact: Option<f32>,
    past_exact_unfiltered: Option<f32>,
    past_loose_unfiltered: Option<(f32, String)>,
    safety_stops: Vec<(usize, usize)>,
    /// For each hypothesis of the pool before the pasts the notes do not bear out are left out that reads the moment
    /// exactly as wanted, which parts of the bear-out test it meets (`bear_out_parts`).
    bear_out: Vec<String>,
    slices: Vec<Seen>,
}

pub fn run(args: &Args) -> Result<(), String> {
    let path = args.value("targets").ok_or("probe-drops needs --targets FILE")?;
    let text = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut by_piece: BTreeMap<String, Vec<(usize, String, bool)>> = BTreeMap::new();
    for line in text.lines().filter(|l| !l.trim().is_empty()) {
        let fields: Vec<&str> = line.split('\t').collect();
        let frame = fields.get(1).and_then(|f| f.parse().ok()).ok_or(format!("bad line {line:?}"))?;
        let by_key = fields.get(3) == Some(&"key");
        by_piece.entry(fields[0].to_string()).or_default().push((frame, fields[2].to_string(), by_key));
    }
    let Setup { pieces, rules, config } = setup(args, "tune", default_rules())?;
    let settled = config.settled();
    for piece in pieces.iter().filter(|p| by_piece.contains_key(&p.id)) {
        let wanted = &by_piece[&piece.id];
        let slices = &piece.slices;
        let main = &piece.analyses[0].1;
        let frames = frame_slices(slices, main.len());
        let mut targets = Vec::new();
        for (frame, reading, by_key) in wanted {
            let label = parse_reading(reading)?;
            let at = frames[*frame];
            let mut start = *frame;
            while start > 0 && main[start - 1] == main[*frame] {
                start -= 1;
            }
            let by_key = *by_key;
            let loose = move |l: &Label| is_loosely(l, &label, by_key);
            let text = reading.clone();
            targets.push(Target {
                at,
                first: frames[start].min(at),
                until: lagged_slice(slices, at, settled.offers.settled_lag),
                exact: Box::new(move |l: &Label| reading_text(l) == text),
                loose: Box::new(loose),
            });
        }
        let places: Vec<(usize, usize)> = targets.iter().map(|t| (t.at, t.until)).collect();
        watch::start(targets);
        let analysis = analyze(slices, &rules, &config.offers.engine);
        let seen = watch::finish();
        let reports =
            wanted.iter().zip(places).zip(seen).map(|(((frame, reading, by_key), (at, until)), seen)| {
                let heard = Heard::at(&analysis, slices, at, settled.offers.settled_lag);
                let pool = OfferPool::for_offers(&heard, &settled.offers);
                let every = OfferPool::with_every_past(&heard, &settled.offers);
                let exact = |l: &Label| reading_text(l) == *reading;
                let target = parse_reading(reading).expect("parsed above");
                let loose = |l: &Label| is_loosely(l, &target, *by_key);
                let offered = pool.as_ref().map_or_else(Vec::new, |pool| {
                    offered_sourced(&heard, pool, &settled.offers)
                        .into_iter()
                        .map(|(h, label, source)| {
                            (reading_text(&label), source, pool.best - pool.score(&heard, h))
                        })
                        .collect()
                });
                let beam: Vec<_> = heard.latest_beam().map_or_else(Vec::new, |b| b.iter().collect());
                let best = beam.first().map(|&h| heard.score(h)).unwrap_or(0.0);
                let reads = |h| heard.reading_at(h, at);
                let beam_exact = beam
                    .iter()
                    .position(|&h| reads(h).is_some_and(|l| exact(&l)))
                    .map(|i| (i, best - heard.score(beam[i])));
                let beam_loose = beam.iter().position(|&h| reads(h).is_some_and(|l| loose(&l))).map(|i| {
                    (
                        i,
                        best - heard.score(beam[i]),
                        reads(beam[i]).map(|l| reading_text(&l)).unwrap_or_default(),
                    )
                });
                let past = |pool: Option<&OfferPool>, test: &dyn Fn(&Label) -> bool| {
                    let pool = pool?;
                    (pool.hypotheses.iter().copied())
                        .filter(|&h| pool.is_merged(h) && reads(h).is_some_and(|l| test(&l)))
                        .map(|h| {
                            (
                                pool.best - pool.score(&heard, h),
                                reads(h).map(|l| reading_text(&l)).unwrap_or_default(),
                            )
                        })
                        .min_by(|a, b| a.0.total_cmp(&b.0))
                };
                let place = place_of(piece, slices[at].start);
                Report {
                    piece: piece.id.clone(),
                    frame: *frame,
                    place,
                    reading: reading.clone(),
                    thin: piece.thin.get(*frame).copied().unwrap_or(false),
                    at,
                    until,
                    offered,
                    beam_exact,
                    beam_loose,
                    past_exact: past(pool.as_deref(), &exact).map(|p| p.0),
                    past_exact_unfiltered: past(every.as_ref(), &exact).map(|p| p.0),
                    past_loose_unfiltered: past(every.as_ref(), &loose),
                    bear_out: every.as_ref().map_or_else(Vec::new, |every| {
                        (every.hypotheses.iter().copied())
                            .filter(|&h| reads(h).is_some_and(|l| exact(&l)))
                            .map(|h| harmo_bench::offered::classes::bear_out_parts(&heard, every, h, &target))
                            .collect()
                    }),
                    safety_stops: (analysis.safety_stops.iter())
                        .filter(|s| at <= s.slice && s.slice <= until)
                        .map(|s| (s.slice, s.held))
                        .collect(),
                    slices: seen.into_iter().map(|s| seen_of(s, slices)).collect(),
                }
            });
        print_json_lines(reports.collect::<Vec<_>>())?;
    }
    Ok(())
}

/// Reports whether `l` is loosely the reading wanted: in its key, or with `by_key` unset, the same chord there.
fn is_loosely(l: &Label, wanted: &Label, by_key: bool) -> bool {
    l.key == wanted.key
        && (by_key || l.tonicized == wanted.tonicized && l.root == wanted.root && l.quality == wanted.quality)
}

fn seen_of(s: SliceSeen, slices: &[harmo::score::slicing::Slice]) -> Seen {
    Seen {
        slice: s.index,
        time: slices[s.index].start,
        exact: s.exact,
        loose: s.loose,
        merged_deficit: s.merged_deficit,
        opening_merged_deficit: s.opening_merged_deficit,
        held_rank: s.held_rank,
        held: s.held,
        openings: s.openings,
    }
}

/// Writes a time as MEASURE.BEAT, beats counted in quarter notes from 1.
fn place_of(piece: &harmo_bench::runner::BenchPiece, time: f64) -> String {
    let bar = piece.measures.iter().rev().find(|m| m.start <= time + 1e-6);
    bar.map_or(format!("{time}"), |m| format!("{}.{}", m.number, time - m.start + 1.0))
}
