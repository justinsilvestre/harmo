//! Judges the keys and chords offered by layer once settled, as the readings offered whole are judged, so that a
//! change to what is offered by layer alone can fail the checks. Each key is judged as the reading of the best
//! hypothesis that holds it, or for a key that no hypothesis offered holds, the first reading's chord in that key, by
//! its key alone, as offered with no reading of the moment's chord in it (`Judged::Bare`); each chord as the reading that holds it, or for a figure heard at the
//! beat its holder's reading with that figure, or for a chord that no hypothesis offered holds, the first reading's
//! key and function with that chord, by its chord alone. The first of each layer is counted apart from the others,
//! so that the keys and chords offered can be judged whatever their rank.

use crate::practical::counts::CategoryCounts;
use crate::practical::key::Judged;
use crate::practical::tally::{OfferedVerdict, PieceExperts};
use crate::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::offers::beat_figure::triad_of;
use harmo::offers::layer::ChordName;
use harmo::offers::layer::heard::{layer_candidates, layer_offers_heard};
use harmo::offers::offer::pool::OfferPool;
use harmo::offers::offered::holders::offered_from;
use harmo::theory::chord::Chord;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use serde::{Deserialize, Serialize};

/// The keys and chords offered by layer, counted at each labelled frame by their verdict on the key alone and on the
/// chord alone: those after the first of each, and the first of each apart.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct LayerAlternatives {
    /// Frames that the main expert labels.
    pub frames: u64,
    pub key: CategoryCounts,
    pub chord: CategoryCounts,
    /// The first key offered by layer at each frame. Older runs lack it.
    #[serde(default)]
    pub first_key: CategoryCounts,
    /// The first chord offered by layer at each frame. Older runs lack it.
    #[serde(default)]
    pub first_chord: CategoryCounts,
}

impl LayerAlternatives {
    pub fn merge(&mut self, other: &LayerAlternatives) {
        self.frames += other.frames;
        let pairs = [
            (&mut self.key, &other.key),
            (&mut self.chord, &other.chord),
            (&mut self.first_key, &other.first_key),
            (&mut self.first_chord, &other.first_chord),
        ];
        for (mine, theirs) in pairs {
            mine.iter_mut().zip(theirs).for_each(|(count, extra)| *count += extra);
        }
    }

    /// Returns every key and every chord offered by layer, the first of each included, or `None` for a run saved
    /// before the first of each was counted.
    pub fn every(&self) -> Option<(CategoryCounts, CategoryCounts)> {
        let first: u64 = self.first_key.iter().chain(&self.first_chord).sum();
        if first == 0 && self.frames > 0 {
            return None;
        }
        let sum = |a: &CategoryCounts, b: &CategoryCounts| std::array::from_fn(|i| a[i] + b[i]);
        Some((sum(&self.key, &self.first_key), sum(&self.chord, &self.first_chord)))
    }
}

/// Counts the keys and chords offered by layer at each labelled frame, `config.offer_lag` after it, by verdict.
pub fn layer_alternatives(
    analysis: &Analysis,
    piece: &BenchPiece,
    count: usize,
    (config, experts): (&EvalConfig, &PieceExperts),
) -> LayerAlternatives {
    let slices = &piece.slices;
    let per_slice: Vec<(Vec<LayerKey>, Vec<Label>)> = (0..slices.len())
        .map(|at| layer_readings(&Heard::at(analysis, slices, at, config.offers.offer_lag), config))
        .collect();
    let (keys, chords): (Vec<Vec<LayerKey>>, Vec<Vec<Label>>) =
        slice_values_by_frame(slices, count, &per_slice).into_iter().unzip();
    let (key_verdicts, chord_verdicts) =
        (layer_key_verdicts(experts, &keys), experts.offered_verdicts(&chords));
    write_layer_sources(analysis, piece, (count, config), &chord_verdicts, experts);
    let mut counts = LayerAlternatives::default();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        counts.frames += 1;
        key_verdicts[frame].iter().take(1).for_each(|v| counts.first_key[v.key as usize] += 1);
        chord_verdicts[frame].iter().take(1).for_each(|v| counts.first_chord[v.chord as usize] += 1);
        key_verdicts[frame].iter().skip(1).for_each(|v| counts.key[v.key as usize] += 1);
        chord_verdicts[frame].iter().skip(1).for_each(|v| counts.chord[v.chord as usize] += 1);
    }
    counts
}

/// A key offered by layer: the reading that stands for it, and how its key is judged alone.
pub type LayerKey = (Label, Judged);

/// Returns the verdicts on the keys offered by layer at each frame, each key judged alone as it was offered.
pub fn layer_key_verdicts(experts: &PieceExperts, keys: &[Vec<LayerKey>]) -> Vec<Vec<OfferedVerdict>> {
    let labels: Vec<Vec<Label>> =
        keys.iter().map(|at| at.iter().map(|(label, _)| *label).collect()).collect();
    let judged =
        |frame: usize, rank: usize| keys[frame].get(rank).map_or(Judged::Alone, |(_, judged)| *judged);
    experts.offered_verdicts_as(&labels, &judged)
}

/// Returns the reading that stands for each key and each chord offered by layer for the slice heard now.
pub fn layer_readings(heard: &Heard, config: &EvalConfig) -> (Vec<LayerKey>, Vec<Label>) {
    let (Some(pool), Some((_, candidates))) =
        (OfferPool::for_offers(heard, &config.offers), layer_candidates(heard, &config.offers))
    else {
        return (vec![], vec![]);
    };
    let held: Vec<Label> = candidates.into_iter().filter_map(|n| heard.reading_at(n, heard.now())).collect();
    let whole = offered_from(heard, &pool, &config.offers);
    let find = |holds: &dyn Fn(&Label) -> bool| held.iter().chain(&whole).find(|l| holds(l)).copied();
    let offers = layer_offers_heard(heard, &config.offers);
    let in_key = |key: Key| {
        let first = held.first().or(whole.first())?;
        Some((Label::new(key, None, first.chord(), first.bass()), Judged::Bare))
    };
    let keys = offers
        .keys
        .iter()
        .filter_map(|&key| find(&|l| l.key == key).map(|l| (l, Judged::Alone)).or_else(|| in_key(key)))
        .collect();
    let chord = |chord: ChordName| {
        let in_harmony = |l: &Label| l.root == chord.root && triad_of(l.quality) == triad_of(chord.quality);
        find(&|l| ChordName::of(l) == chord)
            .or_else(|| {
                find(&in_harmony).map(|l| Label { quality: chord.quality, inversion: chord.inversion, ..l })
            })
            .or_else(|| {
                let named = Chord::new(chord.root, chord.quality);
                let bass = named.members().nth(chord.inversion as usize).unwrap_or(chord.root);
                held.first().or(whole.first()).map(|l| Label::new(l.key, l.tonicized, named, bass))
            })
    };
    (keys, offers.chords.iter().filter_map(|&c| chord(c)).collect())
}

/// Writes, where `HARMO_OFFER_SOURCES` names a directory, one line per chord offered by layer at each labelled frame:
/// the frame, its place, the chord, the step that added it, its shortfall, whether only merged pasts hold it within
/// the margin, whether the notes of the moment support its best holder's chord, and its verdict on the chord alone.
fn write_layer_sources(
    analysis: &Analysis,
    piece: &BenchPiece,
    (count, config): (usize, &EvalConfig),
    verdicts: &[Vec<OfferedVerdict>],
    experts: &PieceExperts,
) {
    use std::fmt::Write as _;
    let Ok(dir) = std::env::var("HARMO_OFFER_SOURCES") else { return };
    let slices = &piece.slices;
    let per_slice: Vec<Vec<harmo::offers::layer::heard::LayerChordSource>> = (0..slices.len())
        .map(|at| {
            harmo::offers::layer::heard::layer_chord_sources(
                &Heard::at(analysis, slices, at, config.offers.offer_lag),
                &config.offers,
            )
        })
        .collect();
    let by_frame = slice_values_by_frame(slices, count, &per_slice);
    let mut text = String::new();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        for (place, ((chord, source, shortfall, merged, support), verdict)) in
            by_frame[frame].iter().zip(&verdicts[frame]).enumerate()
        {
            let letter = crate::offered::lists::letter(verdict.chord);
            let _ = writeln!(
                text,
                "{frame}\t{place}\t{}\t{source}\t{shortfall:.3}\t{merged}\t{support}\t{letter}",
                chord.name()
            );
        }
    }
    let _ = std::fs::write(format!("{dir}/{}.layer.tsv", piece.id), text);
}
