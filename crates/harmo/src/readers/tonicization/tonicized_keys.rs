//! The tonicization equivalence: a passage read as tonicizing a key without leaving the main key,
//! against the same chords read in that key as a short modulation.
//!
//! The line between the two is not clearly drawn, and listeners differ over it
//! (Kostka, Payne and Almén 2023, pp. 298–299, 312; Burstein and Straus 2016, p. 374).
//! A modulation's new tonic is confirmed by a cadence, a tonicization's is not
//! (Caplin, *Cadence*, pp. 588, 591), and a cadence in the new key followed at once by the old key
//! is heard both ways (pp. 121–122).

use crate::readers::tonicization::key_areas::{KeyArea, key_areas};
use crate::score::frames::LabelRuns;
use crate::theory::chord::Quality;
use crate::theory::diatonic::is_diatonic;
use crate::theory::key::{Key, Mode};
use crate::theory::label::Label;
use crate::theory::label::equivalence::is_secondary_function;

/// Returns, for each run of labels, the key the run is written relative to
/// while the reading stays in its own key: the key a chord is applied to,
/// or the key whose tonic triad the run states in root position, in the key of the chord before it,
/// right after a root-position dominant applied to it, an authentic cadential progression in that key.
/// A tonic reached from an inverted dominant or a leading-tone chord is a half cadence of the main key
/// and not a cadence in the other (Caplin, *Cadence*, p. 121, note 198), so it is left out.
pub fn tonicized_keys(labels: &[Option<Label>], runs: &LabelRuns) -> Vec<Option<Key>> {
    let label_of = |index: usize| runs.spans.get(index).and_then(|&(start, _)| labels[start]);
    let tonicized = |index: usize| {
        let label = label_of(index)?;
        applied_key(&label).or_else(|| {
            let before = label_of(index.checked_sub(1)?)?;
            let key = applied_key(&before).filter(|&key| is_root_position_dominant(&before, key))?;
            (label.key == before.key && is_tonic_triad(&label, key)).then_some(key)
        })
    };
    (0..runs.spans.len()).map(tonicized).collect()
}

/// Returns, for each run of labels, whether it is a chord written relative to a tonicized key
/// that a dominant or leading-tone chord applied to that key led into:
/// the run just before it is one, or is another chord of the same tonicized key that was led into so.
/// The chord a secondary function leads to is the one it tonicizes (Kostka, Payne and Almén 2023, p. 256).
pub fn entered_areas(labels: &[Option<Label>], runs: &LabelRuns) -> Vec<bool> {
    let label_of = |index: usize| runs.spans.get(index).and_then(|&(start, _)| labels[start]);
    let mut entered = vec![false; runs.spans.len()];
    for index in 1..runs.spans.len() {
        let (Some(label), Some(before)) = (label_of(index), label_of(index - 1)) else {
            continue;
        };
        let Some(key) = applied_key(&label) else {
            continue;
        };
        let same_area = before.key == label.key && applied_key(&before) == Some(key);
        entered[index] = same_area && (is_secondary_function(&before, key) || entered[index - 1]);
    }
    entered
}

/// Returns, for each run of labels, whether the music after it could go on in the key it is written relative to:
/// the next run's chord is diatonic in that key, as G major after V/V in C is in G major, and G7 is not.
/// For a modulation the music goes on in the new key (Kostka, Payne and Almén 2023, p. 256; Caplin 2024, p. 588).
/// A run written relative to no key, or the last run, goes on where the next chord allows it or nothing follows.
pub fn goes_on_in_tonicized_keys(
    labels: &[Option<Label>],
    runs: &LabelRuns,
    tonicized: &[Option<Key>],
) -> Vec<bool> {
    let label_of = |index: usize| runs.spans.get(index).and_then(|&(start, _)| labels[start]);
    let goes_on = |index: usize| match (tonicized[index], label_of(index + 1)) {
        (Some(key), Some(next)) => is_diatonic(next.chord(), key),
        (Some(_), None) => index + 1 >= runs.spans.len(),
        (None, _) => true,
    };
    (0..runs.spans.len()).map(goes_on).collect()
}

/// Returns, for each frame, the key of the areas around it
/// when the frame lies in a key area that the reading enters from that key and leaves at once for it again,
/// without confirming its own key by a cadence followed by more music in that key.
/// The reading's modulation there could also be heard as a tonicization within the key around it.
pub fn brief_area_homes(labels: &[Option<Label>]) -> Vec<Option<Key>> {
    let areas = key_areas(labels);
    let mut homes = vec![None; labels.len()];
    for window in areas.windows(3) {
        let [before, area, after] = [window[0], window[1], window[2]];
        if before.key == after.key && !is_confirmed(labels, area) {
            homes[area.start..area.end].fill(Some(before.key));
        }
    }
    homes
}

/// Reports whether a key area confirms its key: it holds an authentic cadential progression,
/// a root-position dominant then the root-position tonic triad,
/// and goes on in its key after that tonic to a chord on another root.
/// A cadence followed at once by the old key is heard as a half cadence of that key as well
/// as a cadence in the new one (Caplin, *Cadence*, pp. 121–122), and a key that the music
/// goes on in is a modulation (Kostka, Payne and Almén 2023, p. 256).
fn is_confirmed(labels: &[Option<Label>], area: KeyArea) -> bool {
    let mut chords: Vec<Label> = labels[area.start..area.end].iter().flatten().copied().collect();
    chords.dedup();
    let is_cadence =
        |pair: &[Label]| is_plain_root_position_dominant(&pair[0]) && is_tonic_triad(&pair[1], area.key);
    let Some(arrival) = chords.windows(2).position(is_cadence) else {
        return false;
    };
    chords[arrival + 2..].iter().any(|label| label.root != area.key.tonic)
}

/// Returns the key a chord is applied to, unless it is applied to its own key's tonic in the other mode,
/// which is how some analysts write mixture.
fn applied_key(label: &Label) -> Option<Key> {
    label.tonicized.filter(|target| target.tonic != label.key.tonic)
}

/// Reports whether the label is a dominant triad or seventh in root position in the given key.
fn is_root_position_dominant(label: &Label, key: Key) -> bool {
    label.reference_key() == key
        && label.root == key.tonic + 1
        && matches!(label.quality, Quality::Major | Quality::DominantSeventh)
        && label.inversion == 0
}

fn is_plain_root_position_dominant(label: &Label) -> bool {
    label.tonicized.is_none() && is_root_position_dominant(label, label.key)
}

/// Reports whether the label states the key's tonic triad in root position, not applied to another key.
fn is_tonic_triad(label: &Label, key: Key) -> bool {
    let quality = match key.mode {
        Mode::Major => Quality::Major,
        Mode::Minor => Quality::Minor,
    };
    label.tonicized.is_none() && label.root == key.tonic && label.quality == quality && label.inversion == 0
}

/// Reports whether the label names the chord in the given key, unapplied,
/// on the same root, with the same quality and inversion as the other label.
pub fn is_same_chord_in(label: &Label, key: Key, other: &Label) -> bool {
    label.key == key
        && label.tonicized.is_none()
        && label.root == other.root
        && label.quality == other.quality
        && label.inversion == other.inversion
}
