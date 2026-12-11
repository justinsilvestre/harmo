//! The level-of-detail equivalence: a brief chord that embellishes a chord stated on both sides of it,
//! labelled by one reading and left inside the surrounding chord by the other.
//!
//! Burstein and Straus (2016, pp. 330–331) let an analyst label every chord, passing and neighbor chords
//! included, "or just the underlying harmonies, depending on the level of detail desired".
//! Kostka, Payne and Almén (2023, p. 137) note that some theorists give passing six-four chords
//! no Roman numeral, and Schultz et al. (2018, pp. 67–68) find analysts of the same chorale
//! differing in this way.

use crate::equivalence::pivot::KeyChanges;
use crate::equivalence::six_four::cadential_resolutions;
use harmo::pitch::pitch_class;
use harmo::readers::tonicization::tonicized_keys::tonicized_keys;
use harmo::score::frames::LabelRuns;
use harmo::theory::key::Key;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_same_but_inversion, is_tonic_six_four};

/// A brief run of labels between two statements of another chord.
#[derive(Clone, Copy, Debug)]
pub struct Embellishment {
    pub start: usize,
    pub end: usize,
    pub inner: Label,
    /// The labels just before and just after the run, which name the same chord in any inversion.
    pub around: [Label; 2],
}

/// Reports whether `inner` embellishes the chord that `before` and `after` both state:
/// they name the same chord in any inversion and `inner` names another.
/// A tonic chord between two chords on the dominant is left out:
/// a tonic six-four counts against the dominant only as a cadential six-four
/// (Kostka, Payne and Almén 2023, p. 135), which a six-four after V is not,
/// as with the pedal six-four V–(I64)–V;
/// analysts also write that six-four as a root-position tonic over the held dominant.
/// So is a chord followed by a tonic six-four, as in I–ii6–I64: there the six-four may be cadential
/// and the chord before it a pre-dominant rather than an embellishment of the tonic.
/// The brief chord must be a passing or neighbour chord, its bass held or moving by step from the bass before it
/// and to the bass after it: the embellishing chords that may be left unlabelled are those that "involve a
/// passing or neighbor tone in the bass" (Burstein and Straus 2016, p. 330), as against a chord of its own such
/// as the V7 of I–V7–I in root position.
pub fn is_embellishing(inner: &Label, before: &Label, after: &Label) -> bool {
    let is_tonic = inner.root == inner.reference_key().tonic;
    let is_on_dominant = before.root == before.reference_key().tonic + 1;
    is_same_but_inversion(before, after)
        && !is_same_but_inversion(inner, before)
        && !(is_tonic && is_on_dominant)
        && !is_tonic_six_four(after)
        && is_step_or_held(before, inner)
        && is_step_or_held(inner, after)
}

/// Reports whether the bass moves from one label to the next by at most a whole tone, or stays.
fn is_step_or_held(from: &Label, to: &Label) -> bool {
    let interval = (12 + pitch_class(to.bass()) - pitch_class(from.bass())) % 12;
    interval <= 2 || interval >= 10
}

/// Returns, for each run, the run's labels with the labels on either side,
/// when the run embellishes the chord they state, whatever its length.
pub fn embellishments(labels: &[Option<Label>], runs: &LabelRuns) -> Vec<Option<Embellishment>> {
    (0..runs.spans.len()).map(|index| embellishment(labels, runs, index)).collect()
}

fn embellishment(labels: &[Option<Label>], runs: &LabelRuns, index: usize) -> Option<Embellishment> {
    let (start, end) = runs.spans[index];
    let (before, inner, after) = (labels[start.checked_sub(1)?]?, labels[start]?, (*labels.get(end)?)?);
    is_embellishing(&inner, &before, &after).then_some(Embellishment {
        start,
        end,
        inner,
        around: [before, after],
    })
}

/// A sequence of labels judged against an expert's, such as the engine's first-ranked reading
/// or another analyst's labels, with its embellishing runs and cadential six-fours found once.
pub struct JudgedReading<'a> {
    pub labels: &'a [Option<Label>],
    runs: LabelRuns,
    embellishments: Vec<Option<Embellishment>>,
    resolutions: Vec<Option<usize>>,
    tonicized: Vec<Option<Key>>,
    key_changes: KeyChanges,
}

impl JudgedReading<'_> {
    pub fn new(labels: &[Option<Label>]) -> JudgedReading<'_> {
        let runs = LabelRuns::new(labels);
        let embellishments = embellishments(labels, &runs);
        let resolutions = cadential_resolutions(labels, &runs);
        let tonicized = tonicized_keys(labels, &runs);
        let key_changes = KeyChanges::new(labels);
        JudgedReading { labels, runs, embellishments, resolutions, tonicized, key_changes }
    }

    /// Returns the key that the reading's label at the frame is written relative to
    /// while the reading stays in its own key, if any (see `tonicized_keys`).
    pub fn tonicized_at(&self, frame: usize) -> Option<Key> {
        self.tonicized[self.runs.of[frame] as usize]
    }

    /// Returns the reading's key areas.
    pub fn key_changes(&self) -> &KeyChanges {
        &self.key_changes
    }

    /// Returns the frame where the cadential six-four that the frame lies in resolves to the dominant,
    /// if the frame lies in one.
    pub fn cadential_resolution_at(&self, frame: usize) -> Option<usize> {
        self.resolutions[self.runs.of[frame] as usize]
    }

    /// Returns the embellishing run that the frame lies in, if it lasts at most `limit` frames.
    pub fn embellishment_at(&self, frame: usize, limit: usize) -> Option<Embellishment> {
        let found = self.embellishments[self.runs.of[frame] as usize];
        found.filter(|e| e.end - e.start <= limit)
    }
}

/// Reports whether the notes sounding over an embellishing chord's frames belong to it
/// at least as much as to the chord it embellishes (`sounding` holds one bit per pitch class).
pub fn is_supported(inner: &Label, surrounding: &Label, sounding: &[u16]) -> bool {
    let tones = |label: &Label| {
        label.chord().members().fold(0u16, |mask, m| mask | 1 << harmo::pitch::pitch_class(m))
    };
    let shared = |tones: u16| sounding.iter().map(|&mask| (mask & tones).count_ones()).sum::<u32>();
    shared(tones(inner)) >= shared(tones(surrounding))
}
