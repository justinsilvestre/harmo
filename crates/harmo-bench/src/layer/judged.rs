//! Judges the keys and chords offered by layer at a judging point, as the readings offered whole are judged, so that a
//! change to what is offered by layer alone can fail the checks. Each key is judged as each reading held or offered
//! that holds it, or for a key that no reading held or offered holds, as each such reading's chord in that key, by
//! its key alone, as offered with no reading of the moment's chord in it (`Judged::Bare`); each chord as each reading
//! that holds it, or for a figure heard at the beat each holder's reading with that figure, or for a chord that no
//! reading holds, each reading's key and function with that chord, by its chord alone. The best verdict of each
//! counts, as where a piece has two experts, so that no verdict depends on the order in which the readings are held
//! or offered. Each reading is judged within the reading of the piece of the hypothesis it is drawn from: the one it
//! is offered whole from, or else the first held that gives the moment it (`offered::contexts`). The first of each
//! layer is counted apart from the others, for information.

use crate::judging_point::JudgingPoint;
use crate::offered::contexts::Offer;
use crate::offered::lists::letter;
use crate::offered::sources::sources_folder;
use crate::practical::Category;
use crate::practical::counts::CategoryCounts;
use crate::practical::key::Judged;
use crate::practical::tally::{OfferedVerdict, PieceExperts, better_verdict};

use crate::runner::{BenchPiece, EvalConfig, slice_values_by_frame};
use harmo::engine::model::KeyHypothesisId;
use harmo::engine::search::Analysis;
use harmo::heard::Heard;
use harmo::offers::beat_figure::triad_of;
use harmo::offers::layer::heard::layer_offers_heard;
use harmo::offers::layer::{ChordName, LayerOffers};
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
    /// The verdicts at each labelled frame, so that two runs can be compared moment by moment: consecutive frames alike
    /// written `FIRST+LENGTH KEYS CHORDS`, such as `16+8 ru rdu`, with the letter of the verdict
    /// (`offered::lists::letter`) on each key and on each chord in the order offered, or `-` where none is offered.
    /// Kept for a piece only: merged counts leave it empty. Older runs lack it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moments: Vec<String>,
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

    /// Returns the frames at which something is offered. The keys and chords offered by layer are those of the readings
    /// offered whole (`harmo::offers::layer::heard::layer_offers_of_whole`), so these are also the frames at which a
    /// whole reading is offered. Returns `None` for a run saved before the first of each layer was counted.
    pub fn frames_with_offers(&self) -> Option<u64> {
        self.every().map(|_| self.first_key.iter().sum())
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

/// Counts the keys and chords offered by layer at each labelled frame, `config.offer_lag` after it, by verdict,
/// from the verdicts on the keys and on the chords at each frame (`layer_verdicts_held`).
pub fn layer_alternatives(
    analysis: &Analysis,
    piece: &BenchPiece,
    (key_verdicts, chord_verdicts): (&[Vec<OfferedVerdict>], &[Vec<OfferedVerdict>]),
    (config, experts, point): (&EvalConfig, &PieceExperts, JudgingPoint),
) -> LayerAlternatives {
    let count = key_verdicts.len();
    write_layer_sources(analysis, piece, (count, config, point), chord_verdicts, experts);
    let mut counts = LayerAlternatives::default();
    let mut moments = MomentWriter::default();
    for frame in (0..count).filter(|&frame| experts.is_labelled(frame)) {
        counts.frames += 1;
        key_verdicts[frame].iter().take(1).for_each(|v| counts.first_key[v.key as usize] += 1);
        chord_verdicts[frame].iter().take(1).for_each(|v| counts.first_chord[v.chord as usize] += 1);
        key_verdicts[frame].iter().skip(1).for_each(|v| counts.key[v.key as usize] += 1);
        chord_verdicts[frame].iter().skip(1).for_each(|v| counts.chord[v.chord as usize] += 1);
        let keys = letters(key_verdicts[frame].iter().map(|v| v.key));
        let chords = letters(chord_verdicts[frame].iter().map(|v| v.chord));
        moments.add(frame, format!("{keys} {chords}"));
    }
    counts.moments = moments.finish();
    counts
}

/// Writes the letter of each verdict, or `-` where there is none.
fn letters(categories: impl Iterator<Item = Category>) -> String {
    let letters: String = categories.map(letter).collect();
    if letters.is_empty() { "-".to_string() } else { letters }
}

/// Writes what is recorded at each frame, consecutive frames alike as one entry `FIRST+LENGTH TEXT`.
#[derive(Default)]
struct MomentWriter {
    entries: Vec<String>,
    last: Option<(usize, usize, String)>,
}

impl MomentWriter {
    fn add(&mut self, frame: usize, text: String) {
        match &mut self.last {
            Some((first, length, same)) if *first + *length == frame && *same == text => *length += 1,
            _ => {
                self.flush();
                self.last = Some((frame, 1, text));
            }
        }
    }

    fn flush(&mut self) {
        if let Some((first, length, text)) = self.last.take() {
            self.entries.push(format!("{first}+{length} {text}"));
        }
    }

    fn finish(mut self) -> Vec<String> {
        self.flush();
        self.entries
    }
}

/// A reading that stands for a key or chord offered by layer, and how its key is judged alone.
pub type LayerKey = (Label, Judged);

/// A key or chord offered by layer: every reading that stands for it.
pub type LayerItem = Vec<LayerKey>;

/// A reading that stands for a key or chord offered by layer, with the readings held that give it the moment, and
/// how its key is judged alone.
pub type HeldKey = (Offer, Judged);

/// A key or chord offered by layer: every reading that stands for it, with the readings held that give it.
pub type HeldItem = Vec<HeldKey>;

/// Returns the verdicts on the keys or chords offered by layer at each frame, as `layer_verdicts_held` does, each
/// reading that stands for one judged alone over the frames where it stands for one (`Offer::alone`).
pub fn layer_verdicts(experts: &PieceExperts, items: &[Vec<LayerItem>]) -> Vec<Vec<OfferedVerdict>> {
    let labels: Vec<Vec<Label>> =
        items.iter().map(|at| at.iter().flatten().map(|(label, _)| *label).collect()).collect();
    let mut offers = Offer::alone(&labels).into_iter().map(Vec::into_iter);
    let held: Vec<Vec<HeldItem>> = items
        .iter()
        .map(|at| {
            let mut offers = offers.next().into_iter().flatten();
            let item =
                |item: &LayerItem| item.iter().map(|(_, judged)| (offers.next().unwrap(), *judged)).collect();
            at.iter().map(item).collect()
        })
        .collect();
    layer_verdicts_held(experts, (0, &held), (&[], &[]))
}

/// The readings offered whole at each frame, with their verdicts as `PieceExperts::offered_verdicts` gives them.
pub type JudgedWhole<'a> = (&'a [Vec<Offer>], &'a [Vec<OfferedVerdict>]);

/// Returns the verdicts on the keys or chords offered by layer at each frame from `first` on, one for each: each reading that
/// stands for it judged as offered, its key judged alone as it was offered, and the best verdict on each layer counting. The
/// verdict of a reading also offered whole, judged alike, is taken from `whole`.
pub fn layer_verdicts_held(
    experts: &PieceExperts,
    (first, items): (usize, &[Vec<HeldItem>]),
    (whole, whole_verdicts): JudgedWhole,
) -> Vec<Vec<OfferedVerdict>> {
    let known = |frame: usize, (offer, judged): &HeldKey| {
        let index = whole.get(frame)?.iter().position(|other| *judged == Judged::Alone && offer.is(other))?;
        whole_verdicts[frame].get(index).copied()
    };
    let mut offers: Vec<Vec<Offer>> = Vec::with_capacity(items.len());
    let mut judged: Vec<Vec<Judged>> = Vec::with_capacity(items.len());
    for (frame, at) in items.iter().enumerate() {
        let readings = at.iter().flatten().filter(|reading| known(frame, reading).is_none());
        offers.push(readings.clone().map(|(offer, _)| offer.clone()).collect());
        judged.push(readings.map(|(_, judged)| *judged).collect());
    }
    let verdicts = experts.offered_verdicts_as((first, &offers), &|frame, index| judged[frame][index]);
    let frame_verdicts = |(frame, (at, verdicts)): (usize, (&Vec<HeldItem>, Vec<OfferedVerdict>))| {
        // Where the main expert gives no label, nothing is judged at the frame.
        if !experts.is_labelled(first + frame) {
            return Vec::new();
        }
        let mut verdicts = verdicts.into_iter();
        let mut verdict = |reading: &HeldKey| known(frame, reading).or_else(|| verdicts.next());
        at.iter()
            .filter_map(|item| item.iter().filter_map(&mut verdict).reduce(better_verdict))
            .collect::<Vec<_>>()
    };
    items.iter().zip(verdicts).enumerate().map(frame_verdicts).collect()
}

/// Returns the readings that stand for each key and each chord offered by layer for the slice heard now.
pub fn layer_readings(heard: &Heard, config: &EvalConfig) -> (Vec<LayerItem>, Vec<LayerItem>) {
    let Some(pool) = OfferPool::for_offers(heard, &config.offers) else {
        return (vec![], vec![]);
    };
    let whole = offered_from(heard, &pool, &config.offers);
    layer_readings_of(heard, config, (&whole, &layer_offers_heard(heard, &config.offers)))
}

/// Returns what `layer_readings` returns, given the readings offered whole for the slice heard now and the offers
/// by layer.
pub fn layer_readings_of(
    heard: &Heard,
    config: &EvalConfig,
    (whole, offers): (&[Label], &LayerOffers),
) -> (Vec<LayerItem>, Vec<LayerItem>) {
    let (keys, chords, _) = layer_readings_sourced(heard, config, (whole, offers));
    let drop = |items: Vec<SourcedItem>| -> Vec<LayerItem> {
        items
            .into_iter()
            .map(|item| item.into_iter().map(|(label, judged, _)| (label, judged)).collect())
            .collect()
    };
    (drop(keys), drop(chords))
}

/// A reading that stands for a key or chord offered by layer, how its key is judged alone, and the reading held or
/// offered whole that it is drawn from.
pub type SourcedKey = (Label, Judged, Label);

/// A key or chord offered by layer: every reading that stands for it, each with the reading it is drawn from.
pub type SourcedItem = Vec<SourcedKey>;

/// The hypotheses held, each with its reading of the moment.
pub type HeldReadings = Vec<(KeyHypothesisId, Option<Label>)>;

/// Returns what `layer_readings_of` returns, each reading with the reading held or offered whole that it is drawn
/// from, and the hypotheses held that the readings held are read from, each with its reading of the moment.
pub fn layer_readings_sourced(
    heard: &Heard,
    config: &EvalConfig,
    (whole, offers): (&[Label], &LayerOffers),
) -> (Vec<SourcedItem>, Vec<SourcedItem>, HeldReadings) {
    let Some(pool) = OfferPool::for_offers(heard, &config.offers) else {
        return (vec![], vec![], vec![]);
    };
    let holders: Vec<(KeyHypothesisId, Option<Label>)> = pool.read_hypotheses().collect();
    let held: Vec<Label> = holders.iter().filter_map(|(_, label)| *label).collect();
    let mut readings: Vec<Label> = Vec::new();
    for &label in held.iter().chain(whole) {
        if !readings.contains(&label) {
            readings.push(label);
        }
    }
    let every = |holds: &dyn Fn(&Label) -> bool| -> Vec<(Label, Label)> {
        readings.iter().filter(|l| holds(l)).map(|&l| (l, l)).collect()
    };
    let as_judged = |labels: Vec<(Label, Label)>, judged: Judged| -> SourcedItem {
        let mut item: SourcedItem = Vec::new();
        for (label, source) in labels {
            if !item.iter().any(|(l, _, s)| *l == label && *s == source) {
                item.push((label, judged, source));
            }
        }
        item
    };
    let key = |key: Key| {
        let holders = every(&|l| l.key == key);
        match holders.is_empty() {
            false => as_judged(holders, Judged::Alone),
            true => {
                let in_key = readings.iter().map(|l| (Label::new(key, None, l.chord(), l.bass()), *l));
                as_judged(in_key.collect(), Judged::Bare)
            }
        }
    };
    let chord = |chord: ChordName| {
        let in_harmony = |l: &Label| l.root == chord.root && triad_of(l.quality) == triad_of(chord.quality);
        let named = every(&|l| ChordName::of(l) == chord);
        let labels = if !named.is_empty() {
            named
        } else if readings.iter().any(in_harmony) {
            let refigured = |l: &Label| Label { quality: chord.quality, inversion: chord.inversion, ..*l };
            readings.iter().filter(|l| in_harmony(l)).map(|l| (refigured(l), *l)).collect()
        } else {
            let named = Chord::new(chord.root, chord.quality);
            let bass = named.members().nth(chord.inversion as usize).unwrap_or(chord.root);
            readings.iter().map(|l| (Label::new(l.key, l.tonicized, named, bass), *l)).collect()
        };
        as_judged(labels, Judged::Alone)
    };
    let keys = offers.keys.iter().map(|&k| key(k)).filter(|item| !item.is_empty()).collect();
    let chords = offers.chords.iter().map(|&c| chord(c)).filter(|item| !item.is_empty()).collect();
    (keys, chords, holders)
}

/// Writes, where `HARMO_OFFER_SOURCES` names a directory, one line per chord offered by layer at each labelled frame:
/// the frame, its place, the chord, the step that added it, whether a hypothesis of the pool holds it, whether the notes
/// of the moment support its first holder's chord, and its verdict on the chord alone.
fn write_layer_sources(
    analysis: &Analysis,
    piece: &BenchPiece,
    (count, config, point): (usize, &EvalConfig, JudgingPoint),
    verdicts: &[Vec<OfferedVerdict>],
    experts: &PieceExperts,
) {
    use std::fmt::Write as _;
    let Some(folder) = sources_folder(point) else { return };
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
        for (place, ((chord, source, held, support), verdict)) in
            by_frame[frame].iter().zip(&verdicts[frame]).enumerate()
        {
            let letter = letter(verdict.chord);
            let _ =
                writeln!(text, "{frame}\t{place}\t{}\t{source}\t{held}\t{support}\t{letter}", chord.name());
        }
    }
    let _ = std::fs::write(folder.join(format!("{}.layer.tsv", piece.id)), text);
}
