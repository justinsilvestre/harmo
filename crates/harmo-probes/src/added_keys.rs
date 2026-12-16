//! A probe of the keys that the rules offering a key beside the leading one add to the keys offered by layer: at each
//! labelled frame, each key offered two bars on that neither the keys offered before those rules nor the readings
//! offered whole without them hold, with the rule that added it and the bench's verdict on it, judged as
//! `layer::judged` judges it. The rules are round 63's parallel key and key an applied chord tonicizes, and the
//! change of key placed at another chord, which adds the key with a reading offered whole: beside other readings
//! (`pivot_beside`), or, where the list without it holds the first reading alone (`pivot_alone`), as a reading
//! offered at the time that the key heard at the time recalls.

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::added::parallel_key::parallel_key;
use harmo::offers::added::tonicized_key::tonicized_key;
use harmo::offers::layer::heard::{layer_candidates, layer_offers_from, layer_offers_heard};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_from;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_of;
use harmo_bench::layer::judged::{LayerItem, LayerKey, layer_verdicts};
use harmo_bench::practical::key::{Judged, KeyVerdict};
use harmo_bench::practical::tally::PieceExperts;
use harmo_bench::runner::{BenchPiece, EvalConfig, slice_values_by_frame, top_frames};
use rayon::prelude::*;
use serde::Serialize;

/// One key added by a round 63 rule, over a run of frames with the same key, rule and verdict.
#[derive(Clone, Serialize)]
pub struct AddedKey {
    pub piece: String,
    pub place: String,
    pub first_frame: usize,
    pub frames: usize,
    pub key: String,
    /// `parallel`, `tonicized`, `pivot_alone` or `pivot_beside`.
    pub rule: &'static str,
    /// The bench's verdict on the key alone.
    pub verdict: &'static str,
    /// The relation to an expert's key that the verdict rests on, as `KeyVerdict` names it.
    pub relation: String,
    /// The reading that stands for the key, and the first reading held.
    pub reading: String,
    pub first: String,
    pub experts: Vec<String>,
}

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<AddedKey> {
    pieces.par_iter().flat_map_iter(|piece| piece_added(piece, rules, config)).collect()
}

type SliceKeys = Vec<(LayerKey, Option<&'static str>)>;

fn piece_added(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<AddedKey> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let count = top_frames(&analysis, piece).len();
    let settled = config.settled();
    let slices = &piece.slices;
    let per_slice: Vec<SliceKeys> = (0..slices.len())
        .map(|at| slice_keys(&Heard::at(&analysis, slices, at, settled.offers.offer_lag), &settled))
        .collect();
    let frames = slice_values_by_frame(slices, count, &per_slice);
    let keys: Vec<Vec<LayerKey>> = frames.iter().map(|f| f.iter().map(|(k, _)| *k).collect()).collect();
    let labels: Vec<Vec<Label>> = keys.iter().map(|at| at.iter().map(|(l, _)| *l).collect()).collect();
    let experts = PieceExperts::new(piece, &settled);
    let items: Vec<Vec<LayerItem>> = keys.iter().map(|at| at.iter().map(|k| vec![*k]).collect()).collect();
    let verdicts = layer_verdicts(&experts, &items);
    let ranks = labels.iter().map(Vec::len).max().unwrap_or(0);
    let relations: Vec<Vec<Option<KeyVerdict>>> = (0..ranks)
        .map(|rank| {
            let judged = |frame: usize| keys[frame].get(rank).map_or(Judged::Alone, |(_, judged)| *judged);
            experts
                .key_relations_of(&labels.iter().map(|at| at.get(rank).copied()).collect::<Vec<_>>(), &judged)
        })
        .collect();
    let mut found: Vec<AddedKey> = Vec::new();
    for frame in (0..count).filter(|&f| experts.is_labelled(f)) {
        for (rank, ((label, _), rule)) in frames[frame].iter().enumerate() {
            let (Some(rule), Some(verdict)) = (rule, verdicts[frame].get(rank)) else { continue };
            let next = AddedKey {
                piece: piece.id.clone(),
                place: place_of(&piece.measures, frame).unwrap_or_default(),
                first_frame: frame,
                frames: 1,
                key: label.key.name(),
                rule,
                verdict: verdict.key.name(),
                relation: relations[rank][frame]
                    .map_or_else(String::new, |r| format!("{r:?}").to_lowercase()),
                reading: text(label),
                first: labels[frame].first().map(text).unwrap_or_default(),
                experts: piece
                    .analyses
                    .iter()
                    .filter_map(|(_, l)| l.get(frame).copied().flatten())
                    .map(|l| text(&l))
                    .collect(),
            };
            let continues = found.iter_mut().rev().find(|last| {
                last.key == next.key
                    && last.rule == next.rule
                    && last.relation == next.relation
                    && last.first_frame + last.frames == frame
            });
            match continues {
                Some(last) if last.verdict == next.verdict => last.frames += 1,
                _ => found.push(next),
            }
        }
    }
    found
}

/// Returns the reading standing for each key offered by layer, as `layer::judged` finds it, with the round 63 rule
/// that added the key, if one did.
fn slice_keys(heard: &Heard, config: &EvalConfig) -> SliceKeys {
    let (Some(pool), Some((_, candidates))) =
        (OfferPool::heard(heard), layer_candidates(heard, &config.offers))
    else {
        return vec![];
    };
    let held: Vec<Label> = candidates.into_iter().filter_map(|n| heard.reading_at(n, heard.now())).collect();
    let whole = offered_from(heard, &pool, &config.offers);
    let without_pivot = config.offers.without_pivot_rules();
    let before = offered_from(heard, &pool, &without_pivot);
    let pivot = if before.len() == 1 { "pivot_alone" } else { "pivot_beside" };
    let base: Vec<Key> = layer_offers_from(heard, &pool, &config.offers).keys;
    let (parallel, applied) = (parallel_key(heard, &pool), tonicized_key(heard, &pool));
    let rule = |key: Key| -> Option<&'static str> {
        if base.contains(&key) || before.iter().any(|l| l.key == key) {
            return None;
        }
        if parallel == Some(key) {
            Some("parallel")
        } else if applied == Some(key) {
            Some("tonicized")
        } else if whole.iter().any(|l| l.key == key) {
            Some(pivot)
        } else {
            None
        }
    };
    let find = |key: Key| held.iter().chain(&whole).find(|l| l.key == key).map(|l| (*l, Judged::Alone));
    let in_key = |key: Key| {
        let first = held.first().or(whole.first())?;
        Some((Label::new(key, None, first.chord(), first.bass()), Judged::Bare))
    };
    let offers = layer_offers_heard(heard, &config.offers);
    offers.keys.iter().filter_map(|&key| Some((find(key).or_else(|| in_key(key))?, rule(key)))).collect()
}

fn text(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}
