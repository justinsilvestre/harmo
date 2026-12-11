//! Trial: offers a second harmony, another root and triad than the first reading's, where the notes sounding at
//! the moment spell it better than they spell the first reading's chord.
//!
//! The scores rarely hold a second harmony close to the first, so its evidence comes from the notes alone: a chord
//! whose root and third both sound and which fits the notes strictly better than the first reading's chord, by the
//! template fit of the surface split (Pardo and Birmingham 2002). A chord is identified by the notes that sound, and
//! without its root a chord "might be heard" as another (Kostka, Payne and Almén 2023, p. 121).

use super::figure_offers::BEAT_LEVEL;
use super::offer_pool::OfferPool;
use super::surface_fit::{PcSet, PcWeights, fit};
use crate::engine::model::KeyHypothesisId;
use crate::heard::Heard;
use crate::pitch::{Tpc, pitch_class};
use crate::rules::function_vocabulary::interpret;
use crate::theory::chord::{Chord, Quality};
use crate::theory::label::Label;
use std::sync::OnceLock;

/// The chord qualities a second harmony may take.
pub(super) const QUALITIES: [Quality; 9] = [
    Quality::Major,
    Quality::Minor,
    Quality::Diminished,
    Quality::Augmented,
    Quality::DominantSeventh,
    Quality::MinorSeventh,
    Quality::MajorSeventh,
    Quality::DiminishedSeventh,
    Quality::HalfDiminishedSeventh,
];

/// The stretch of music whose notes are the evidence.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Window {
    /// The slice at the moment.
    Moment,
    /// The beat that holds the moment, up to the report point.
    Beat,
    /// Either: the moment first, then the beat.
    Either,
}

/// The trial's settings, read once from `HARMO_SECOND` (window: moment, beat or either) and `HARMO_SECOND_AT`
/// (where in the list: end, or second).
pub fn settings() -> (Window, bool) {
    static SETTINGS: OnceLock<(Window, bool)> = OnceLock::new();
    *SETTINGS.get_or_init(|| {
        let window = match std::env::var("HARMO_SECOND").as_deref() {
            Ok("beat") => Window::Beat,
            Ok("either") => Window::Either,
            _ => Window::Moment,
        };
        (window, std::env::var("HARMO_SECOND_AT").as_deref() == Ok("second"))
    })
}

/// Returns the second harmony that the notes at the moment spell, named in the first key offered in which the
/// vocabulary reads it, with the lowest member sounding at the moment as its bass; `None` where no harmony offered
/// yet is spelled better. With `HARMO_SECOND_HELD` set, it is named instead in the key of the best-scoring
/// hypothesis of the pool that hears that harmony at the moment, whatever its gap, where one does: benched, that
/// added unexplained keys faster than it earned acceptable readings.
pub fn second_harmony_reading(
    heard: &Heard,
    pool: &OfferPool,
    offered: &[(KeyHypothesisId, Label)],
) -> Option<(KeyHypothesisId, Label)> {
    let &(first_holder, _) = offered.first()?;
    let windows = match settings().0 {
        Window::Moment => vec![Window::Moment],
        Window::Beat => vec![Window::Beat],
        Window::Either => vec![Window::Moment, Window::Beat],
    };
    let chord = windows.into_iter().find_map(|window| best_other_chord(heard, window, offered))?;
    if std::env::var_os("HARMO_SECOND_BEAT_TOO").is_some()
        && !fits_beat_as_well(heard, chord, offered[0].1.chord())
    {
        return None;
    }
    let bass = lowest_member(heard, chord)?;
    let is_held_key = std::env::var_os("HARMO_SECOND_HELD").is_some();
    let holder = is_held_key.then(|| held_reading(heard, pool, chord)).flatten();
    let label = match holder {
        Some((_, held)) => Label::new(held.key, held.tonicized, chord, bass),
        None => offered.iter().find_map(|(_, label)| named_in(*label, chord, bass))?,
    };
    let holder = holder.map_or(first_holder, |(h, _)| h);
    (!offered.iter().any(|(_, seen)| *seen == label)).then_some((holder, label))
}

/// Returns the chord, of another harmony than every reading offered, that fits the window's notes best, where its
/// root and third sound there and it fits them strictly better than the first reading's chord.
fn best_other_chord(heard: &Heard, window: Window, offered: &[(KeyHypothesisId, Label)]) -> Option<Chord> {
    let (weights, spelled) = window_notes(heard, window);
    let first = offered.first()?.1.chord();
    let first_fit = fit(set_of(first), &weights);
    let harmony = |chord: Chord| (pitch_class(chord.root), chord.quality.triad().unwrap_or(chord.quality));
    let is_offered = |chord: Chord| offered.iter().any(|(_, label)| harmony(label.chord()) == harmony(chord));
    let sounds = |tpc: Tpc| weights[pitch_class(tpc) as usize] > 0.0;
    let candidates = spelled.iter().flat_map(|&root| QUALITIES.iter().map(move |&q| Chord::new(root, q)));
    candidates
        .filter(|&chord| chord.members().take(sounding_members()).all(sounds) && !is_offered(chord))
        .map(|chord| (chord, fit(set_of(chord), &weights)))
        .filter(|&(_, score)| score > first_fit + 1e-9)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(chord, _)| chord)
}

/// The chord members that must sound in the window: the root and third, or with `HARMO_SECOND_FULL` the whole triad.
fn sounding_members() -> usize {
    if std::env::var_os("HARMO_SECOND_FULL").is_some() { 3 } else { 2 }
}

/// Reports whether the chord fits the notes of the moment's beat at least as well as the first reading's chord.
fn fits_beat_as_well(heard: &Heard, chord: Chord, first: Chord) -> bool {
    let (weights, _) = window_notes(heard, Window::Beat);
    fit(set_of(chord), &weights) >= fit(set_of(first), &weights) - 1e-9
}

/// Returns how long each pitch class sounds in the window, and the spellings sounding there.
pub(super) fn window_notes(heard: &Heard, window: Window) -> (PcWeights, Vec<Tpc>) {
    let (slices, now) = (heard.slices(), heard.now());
    let range = match window {
        Window::Beat => {
            let onset = (0..=now).rev().find(|&i| slices[i].metric_level >= BEAT_LEVEL).unwrap_or(now);
            let end = (now + 1..=heard.last())
                .find(|&i| slices[i].metric_level >= BEAT_LEVEL)
                .unwrap_or(heard.last() + 1);
            onset..end
        }
        _ => now..now + 1,
    };
    let mut weights = [0.0; 12];
    let mut spelled = Vec::new();
    for slice in &slices[range] {
        let mut seen: PcSet = 0;
        for note in &slice.notes {
            let class = pitch_class(note.tpc);
            if seen & (1 << class) == 0 {
                weights[class as usize] += slice.duration;
                seen |= 1 << class;
            }
            if !spelled.contains(&note.tpc) {
                spelled.push(note.tpc);
            }
        }
    }
    (weights, spelled)
}

pub(super) fn set_of(chord: Chord) -> PcSet {
    chord.members().fold(0, |set, tpc| set | 1 << pitch_class(tpc))
}

/// Returns the chord's member that sounds lowest at the moment.
fn lowest_member(heard: &Heard, chord: Chord) -> Option<Tpc> {
    let slice = &heard.slices()[heard.now()];
    slice.notes.iter().find_map(|note| chord.members().find(|&m| pitch_class(m) == pitch_class(note.tpc)))
}

/// Returns the best-scoring hypothesis of the pool whose reading of the moment has the chord's root and triad.
fn held_reading(heard: &Heard, pool: &OfferPool, chord: Chord) -> Option<(KeyHypothesisId, Label)> {
    let triad = |q: Quality| q.triad().unwrap_or(q);
    let is_same = |label: &Label| {
        pitch_class(label.root) == pitch_class(chord.root) && triad(label.quality) == triad(chord.quality)
    };
    pool.hypotheses
        .iter()
        .filter_map(|&h| Some((h, heard.reading_at(h, heard.now())?)))
        .find(|(_, label)| is_same(label))
}

/// Names the chord in the first reading's key, as the vocabulary reads it there, diatonic before applied.
fn named_in(first: Label, chord: Chord, bass: Tpc) -> Option<Label> {
    let function = interpret(first.key, chord).into_iter().next()?;
    Some(Label::new(function.key, function.tonicized, chord, bass))
}
