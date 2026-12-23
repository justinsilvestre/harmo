//! A probe of the keys and chords offered by layer at each moment, as `layer::judged` judges them at
//! `EvalConfig::judged_at`: one record for each slice that covers a labelled frame, with each key and chord offered and the bench's verdict on it
//! at the first labelled frame. The names are plain text, so that the records of two builds of the engine can be
//! matched by piece and time and their offers compared.

use harmo::engine::ruleset::RuleSet;
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::layer::ChordName;
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_from;
use harmo::score::frames::frame_slices;
use harmo::theory::label::Label;
use harmo_bench::compare_runs::position::place_at;
use harmo_bench::layer::judged::{LayerItem, LayerKey, layer_readings, layer_verdicts};
use harmo_bench::practical::key::{Judged, KeyVerdict};
use harmo_bench::practical::tally::{OfferedVerdict, PieceExperts};
use harmo_bench::runner::{BenchPiece, EvalConfig, slice_values_by_frame, top_frames};
use rayon::prelude::*;
use serde::Serialize;

/// The keys and chords offered by layer for one slice, judged at the first labelled frame it covers.
#[derive(Clone, Serialize)]
pub struct SliceOffers {
    pub piece: String,
    pub place: String,
    /// The slice's start in quarter notes.
    pub time: f64,
    pub first_frame: usize,
    /// The labelled frames that the slice covers.
    pub frames: usize,
    pub experts: Vec<String>,
    /// The first reading offered whole.
    pub first: String,
    pub keys: Vec<Offered>,
    pub chords: Vec<Offered>,
}

/// A key or chord offered by layer, with the bench's verdict on it alone.
#[derive(Clone, Serialize)]
pub struct Offered {
    pub name: String,
    pub verdict: &'static str,
    /// For a key, the relation to an expert's key that the verdict rests on, as `KeyVerdict` names it, and how the
    /// key is judged (`Judged`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub relation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub judged: Option<String>,
}

pub fn probe(pieces: &[BenchPiece], rules: &RuleSet, config: &EvalConfig) -> Vec<SliceOffers> {
    pieces.par_iter().flat_map_iter(|piece| piece_offers(piece, rules, config)).collect()
}

type SliceReadings = (Vec<LayerItem>, Vec<LayerItem>, Option<Label>);

fn piece_offers(piece: &BenchPiece, rules: &RuleSet, config: &EvalConfig) -> Vec<SliceOffers> {
    let analysis = analyze(&piece.slices, rules, &config.offers.engine);
    let count = top_frames(&analysis, piece).len();
    let judged = config.judged();
    let slices = &piece.slices;
    let per_slice: Vec<SliceReadings> = (0..slices.len())
        .map(|at| slice_readings(&Heard::at(&analysis, slices, at, judged.offers.offer_lag), &judged))
        .collect();
    let by_frame = slice_values_by_frame(slices, count, &per_slice);
    // Each key and chord is named, and its relation found, by the first reading that stands for it.
    let first = |items: &Vec<LayerItem>| -> Vec<LayerKey> { items.iter().map(|item| item[0]).collect() };
    let layer_keys: Vec<Vec<LayerKey>> = by_frame.iter().map(|(k, _, _)| first(k)).collect();
    let keys: Vec<Vec<Label>> = layer_keys.iter().map(|at| at.iter().map(|(l, _)| *l).collect()).collect();
    let chords: Vec<Vec<Label>> =
        by_frame.iter().map(|(_, c, _)| first(c).into_iter().map(|(l, _)| l).collect()).collect();
    let experts = PieceExperts::new(piece, config);
    let key_items: Vec<Vec<LayerItem>> = by_frame.iter().map(|(k, _, _)| k.clone()).collect();
    let chord_items: Vec<Vec<LayerItem>> = by_frame.iter().map(|(_, c, _)| c.clone()).collect();
    let (key_verdicts, chord_verdicts) =
        (layer_verdicts(&experts, &key_items), layer_verdicts(&experts, &chord_items));
    let ranks = keys.iter().map(Vec::len).max().unwrap_or(0);
    let relations: Vec<Vec<Option<KeyVerdict>>> = (0..ranks)
        .map(|rank| {
            let judged =
                |frame: usize| layer_keys[frame].get(rank).map_or(Judged::Alone, |(_, judged)| *judged);
            experts
                .key_relations_of(&keys.iter().map(|at| at.get(rank).copied()).collect::<Vec<_>>(), &judged)
        })
        .collect();
    let named = |readings: &[Label],
                 verdicts: &[OfferedVerdict],
                 name: &dyn Fn(&Label, &OfferedVerdict) -> Offered| {
        readings.iter().zip(verdicts).map(|(l, v)| name(l, v)).collect::<Vec<_>>()
    };
    let frame_slice = frame_slices(slices, count);
    let mut found: Vec<SliceOffers> = Vec::new();
    for frame in (0..count).filter(|&f| experts.is_labelled(f)) {
        let slice = frame_slice[frame];
        if let Some(last) = found.last_mut().filter(|last| frame_slice[last.first_frame] == slice) {
            last.frames += 1;
            continue;
        }
        let time = slices[slice].start;
        found.push(SliceOffers {
            piece: piece.id.clone(),
            place: place_at(&piece.measures, time).unwrap_or_default(),
            time,
            first_frame: frame,
            frames: 1,
            experts: piece
                .analyses
                .iter()
                .filter_map(|(_, l)| l.get(frame).copied().flatten())
                .map(|l| text(&l))
                .collect(),
            first: by_frame[frame].2.as_ref().map(text).unwrap_or_default(),
            keys: layer_keys[frame]
                .iter()
                .zip(&key_verdicts[frame])
                .enumerate()
                .map(|(rank, ((l, judged), v))| Offered {
                    name: l.key.name(),
                    verdict: v.key.name(),
                    relation: relations[rank][frame].map(|r| format!("{r:?}")),
                    judged: Some(format!("{judged:?}")),
                })
                .collect(),
            chords: named(&chords[frame], &chord_verdicts[frame], &|l, v| Offered {
                name: ChordName::of(l).name(),
                verdict: v.chord.name(),
                relation: None,
                judged: None,
            }),
        });
    }
    found
}

/// Returns the readings standing for the keys and chords offered by layer, as `layer::judged` finds them, and the
/// first reading offered whole.
fn slice_readings(heard: &Heard, config: &EvalConfig) -> SliceReadings {
    let (keys, chords) = layer_readings(heard, config);
    let first =
        OfferPool::heard(heard).and_then(|pool| offered_from(heard, &pool, &config.offers).first().copied());
    (keys, chords, first)
}

fn text(label: &Label) -> String {
    format!("{}: {}", label.key.name(), label.figure())
}
