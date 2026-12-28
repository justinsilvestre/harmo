//! A trial's probe: every reading weighed at each slice, offered or too costly, with its prices and the bench's verdict.

use super::offered::contexts::{HeldPaths, Offer, first_frames};
use super::offered::ways::Kept;
use super::practical::tally::PieceExperts;
use super::runner::{BenchPiece, EvalConfig};
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offering;
use harmo::offers::order::cost::costs;
use harmo::offers::order::{Moment, standings};
use harmo::theory::label::Label;
use rayon::prelude::*;
use serde_json::{Value, json};

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<Value> {
    pieces.par_iter().map(|piece| one(piece, rules, config)).collect()
}

fn one(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Value {
    let config = config.judged();
    let slices = &piece.slices;
    let analysis = analyze(slices, rules, &config.offers.engine);
    let count = piece.analyses[0].1.len();
    let frames = first_frames(slices, count);
    let experts = PieceExperts::new(piece, &config);
    let mut kept = Kept::default();
    let mut rows = Vec::new();
    for at in 0..slices.len() {
        let slice = &slices[at];
        let heard = Heard::at(&analysis, slices, at, config.offers.offer_lag);
        let mut row = json!({"t": slice.start, "d": slice.duration, "l": slice.metric_level, "m": slice.measure,
            "p": slice.phrase, "f": (frames[at]..frames[at + 1]).filter(|&f| experts.is_labelled(f)).count(),
            "x": piece.analyses.iter().filter_map(|(_, l)| l.get(frames[at]).copied().flatten()).map(|l| name(&l)).collect::<Vec<_>>(),
            "n": slice.notes.iter().map(|n| n.midi).collect::<Vec<_>>()});
        if let Some(pool) = OfferPool::for_offers(&heard, &config.offers) {
            let found = offering(&heard, &pool, &config.offers);
            let offered: Vec<_> = found.offered.into_items().into_iter().map(|(given, _)| given).collect();
            let listed = offered.len();
            let all: Vec<_> =
                offered.into_iter().chain(found.not_listed.into_iter().map(|(given, _)| given)).collect();
            let labels: Vec<Label> = all.iter().map(|given| given.label()).collect();
            let mut paths = HeldPaths::new(heard, Some(&pool), &frames, (piece, &config, &mut kept));
            let offers: Vec<Offer> =
                all.iter().map(|given| paths.offer(&given.givers(), given.label())).collect();
            let kinds = if frames[at + 1] > frames[at] {
                experts.offered_kinds_from(frames[at], &[offers]).remove(0)
            } else {
                vec![]
            };
            let moment = Moment::of(&heard);
            let (stand, cost) = (standings(&moment, &labels), costs(&moment, &labels));
            row["o"] = json!(listed);
            row["k"] = moment.keys.short_of_first().iter().map(|k| (k * 100.0).round() / 100.0).collect();
            row["r"] = labels
                .iter()
                .enumerate()
                .map(|(i, label)| {
                    let whole = stand[i][0].cost.expect("a cost");
                    json!([
                        name(label),
                        format!("{}{:?}", label.root, label.quality),
                        whole.chord,
                        whole.key,
                        cost[i].total(),
                        cost[i].key.amount,
                        kinds.get(i).map(|kind| kind.category() as usize),
                        whole.place().0
                    ])
                })
                .collect();
        }
        rows.push(row);
    }
    json!({"id": piece.id, "s": rows})
}

fn name(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}

pub fn arrivals(pieces: &[BenchPiece]) -> Vec<Value> {
    pieces
        .par_iter()
        .map(|piece| json!({"id": piece.id, "c": harmo::offers::order::look_back::arrivals(&piece.slices)}))
        .collect()
}
