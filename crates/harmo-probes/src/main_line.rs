//! Trial: which line of chords and keys to print.
use harmo::engine::fast_hash::FastHashMap;
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::{Analysis, analyze};
use harmo::heard::Heard;
use harmo::offers::offered::holders::offered_given_at;
use harmo::offers::order::tied_groups;
use harmo::offers::told::{goes_on, histories_before};
use harmo::score::slicing::Slice;
use harmo::theory::label::Label;
use harmo_bench::practical::CATEGORIES;
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig, hypothesis_frames, slice_values_by_frame};
use rayon::prelude::*;
use serde::Serialize;
use std::time::Instant;

#[derive(Serialize)]
pub struct Row {
    piece: String,
    bars: usize,
    seconds: [f64; 3],
    ties: f64,
    lines: Vec<Line>,
    expert: Counts,
}
#[derive(Serialize, Default)]
struct Counts { spans: usize, keys: usize }
#[derive(Serialize)]
struct Line {
    name: &'static str,
    counts: Counts,
    /// Quarters ranked first, lower, not offered: two bars later, and at the end.
    settled: [f64; 3],
    end: [f64; 3],
    /// Frames labelled, exact, key exact, and by verdict group.
    frames: usize, exact: usize, key: usize, groups: [usize; 5],
    text: Vec<(f64, String, String)>,
}

type Ranked = Vec<Vec<(Label, usize)>>;

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<Row> {
    pieces.par_iter().map(|piece| row(piece, rules, config)).collect()
}

fn ranked(analysis: &Analysis, slices: &[Slice], config: &EvalConfig, lag: f64) -> Ranked {
    let offers = harmo::offers::config::OfferConfig { offer_lag: lag, ..config.offers.settled() };
    (0..slices.len()).map(|at| {
        let labels: Vec<Label> = offered_given_at(analysis, slices, at, &offers).iter().map(|(g, _)| g.label()).collect();
        let groups = tied_groups(&Heard::at(analysis, slices, at, lag), &labels);
        labels.into_iter().zip(groups).collect()
    }).collect()
}

fn row(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Row {
    let slices = &piece.slices;
    let t = Instant::now();
    let analysis = analyze(slices, rules, &config.offers.engine);
    let search = t.elapsed().as_secs_f64();
    let t = Instant::now();
    let settled = ranked(&analysis, slices, config, config.offers.settled().offer_lag);
    let offering = t.elapsed().as_secs_f64();
    let end = ranked(&analysis, slices, config, 1e9);
    let t = Instant::now();
    let path_settled = path(&analysis, slices, &settled);
    let paths = t.elapsed().as_secs_f64();
    let path_end = path(&analysis, slices, &end);
    let stored = {
        let heard = Heard::at(&analysis, slices, 0, 0.0).to_the_end();
        let at = |i| heard.reading_at(analysis.settled[0], i);
        (0..slices.len()).map(at).collect::<Vec<_>>()
    };
    let likeliest = {
        let heard = Heard::at(&analysis, slices, slices.len() - 1, 0.0).to_the_end();
        let told = harmo::offers::told::ToldHistory::of(&heard, &analysis.settled);
        (0..slices.len()).map(|i| told.label_at(i)).collect::<Vec<_>>()
    };
    let ties = settled.iter().zip(slices).filter(|(o, _)| o.iter().filter(|x| x.1 == 0).count() > 1).map(|(_, s)| s.duration).sum::<f64>();
    let first = |r: &Ranked| r.iter().map(|o| o.first().map(|x| x.0)).collect::<Vec<_>>();
    let lines = [("stored", stored), ("likeliest", likeliest), ("first_settled", first(&settled)), ("first_end", first(&end)),
        ("path_settled", path_settled), ("path_end", path_end)];
    let experts = PieceExperts::new(piece, config);
    let count = piece.analyses[0].1.len();
    let _ = hypothesis_frames;
    let lines = lines.into_iter().map(|(name, labels)| {
        let frames = slice_values_by_frame(slices, count, &labels);
        let kinds = experts.kinds_of(&frames);
        let mut line = Line { name, counts: Counts::default(), settled: standing(slices, &labels, &settled),
            end: standing(slices, &labels, &end), frames: 0, exact: 0, key: 0, groups: [0; 5], text: vec![] };
        for (f, kind) in kinds.iter().enumerate() {
            let Some(kind) = kind else { continue };
            line.frames += 1;
            let expert = piece.analyses[0].1[f];
            line.exact += usize::from(frames[f] == expert);
            line.key += usize::from(frames[f].map(|l| l.key) == expert.map(|l| l.key));
            line.groups[CATEGORIES.iter().position(|c| *c == kind.any.category()).unwrap()] += 1;
        }
        let mut last: Option<Label> = None;
        for (i, label) in labels.iter().enumerate() {
            if let Some(l) = label && last != Some(*l) {
                line.counts.spans += 1;
                line.counts.keys += usize::from(last.is_some_and(|p| p.key != l.key));
                line.text.push((slices[i].start, l.key.name(), l.figure()));
                last = Some(*l);
            }
        }
        line
    }).collect();
    let mut expert = Counts::default();
    let mut last: Option<Label> = None;
    for l in piece.analyses[0].1.iter().flatten() {
        if last != Some(*l) {
            expert.spans += 1;
            expert.keys += usize::from(last.is_some_and(|p| p.key != l.key));
            last = Some(*l);
        }
    }
    Row { piece: piece.id.clone(), bars: piece.measures.len(), seconds: [search, offering, paths], ties, lines, expert }
}

fn standing(slices: &[Slice], labels: &[Option<Label>], ranked: &Ranked) -> [f64; 3] {
    let mut out = [0.0; 3];
    for ((slice, label), offered) in slices.iter().zip(labels).zip(ranked) {
        let rank = offered.iter().find(|(l, _)| Some(*l) == *label).map(|x| x.1);
        out[match rank { Some(0) => 0, Some(_) => 1, None => 2 }] += slice.duration;
    }
    out
}

/// The history held at the end whose readings are ranked first for the most music, and of those, offered for the most.
fn path(analysis: &Analysis, slices: &[Slice], ranked: &Ranked) -> Vec<Option<Label>> {
    type Node = (KeyHypothesisId, Label);
    type Worth = (f64, f64);
    let heard = Heard::at(analysis, slices, 0, 0.0).to_the_end();
    let worth = |at: usize, label: Label| -> Worth {
        let d = slices[at].duration;
        match ranked[at].iter().find(|(l, _)| *l == label).map(|x| x.1) {
            Some(0) => (d, d), Some(_) => (0.0, d), None => (0.0, 0.0),
        }
    };
    let own = |h: KeyHypothesisId| heard.segment(h).label();
    let last = slices.len() - 1;
    let mut layers: Vec<FastHashMap<Node, (Worth, Option<Node>)>> = vec![Default::default(); slices.len()];
    for &h in &analysis.settled {
        let l = own(h);
        layers[last].insert((h, l), (worth(last, l), None));
    }
    let better = |a: Worth, b: Worth| a.0 > b.0 + 1e-9 || (a.0 > b.0 - 1e-9 && a.1 > b.1 + 1e-9);
    for at in (1..=last).rev() {
        let mut nodes: Vec<(Node, Worth)> = layers[at].iter().map(|(n, (w, _))| (*n, *w)).collect();
        nodes.sort_by_key(|((h, _), _)| h.0);
        let mut earlier: FastHashMap<Node, (Worth, Option<Node>)> = Default::default();
        for (node, w) in nodes {
            for before in histories_before(&heard, node.0) {
                if before == KeyHypothesisId::NONE { continue; }
                let label = if goes_on(&heard, before, node.0) { node.1 } else { own(before) };
                let gain = worth(at - 1, label);
                let total = (w.0 + gain.0, w.1 + gain.1);
                let entry = earlier.entry((before, label)).or_insert((total, Some(node)));
                if better(total, entry.0) { *entry = (total, Some(node)); }
            }
        }
        layers[at - 1] = earlier;
    }
    let mut starts: Vec<(usize, Node, Worth)> = Vec::new();
    for (at, layer) in layers.iter().enumerate() {
        for (node, (w, _)) in layer {
            if heard.parent_of(node.0) == KeyHypothesisId::NONE { starts.push((at, *node, *w)); }
        }
    }
    starts.sort_by_key(|(at, (h, _), _)| (*at, h.0));
    let mut best = starts[0];
    for s in starts { if better(s.2, best.2) { best = s; } }
    let mut node = Some(best.1);
    let mut out = vec![None; best.0];
    for layer in &layers[best.0..] {
        let n = node.expect("a node at each slice");
        out.push(Some(n.1));
        node = layer[&n].1;
    }
    out
}
