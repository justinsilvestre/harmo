//! The cadential six-four equivalence: a tonic six-four over the dominant in the bass,
//! resolving to the dominant over the same bass, labelled I64 by one reading and V by the other.
//!
//! Kostka, Payne and Almén (2023, p. 135) write the cadential six-four as I64 resolving to V or V7,
//! note that it "does not represent a tonic triad", and allow it to be written as V64–53 instead.
//! Caplin (Cadence, pp. 23, 59) analyses it as an embellishment of a root-position dominant,
//! its six-four intervals above the bass acting as suspensions.

use harmo::pitch::pitch_class;
use harmo::score::frames::LabelRuns;
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::is_tonic_six_four;

/// Returns, for each run of labels, the frame where it resolves to the dominant,
/// when the run is a cadential six-four as labelled: a tonic six-four followed by
/// a root-position dominant triad or seventh in the same key and tonicization,
/// and not preceded by a chord on the dominant, in whatever key it is labelled,
/// as in the pedal six-four V–I64–V (Kostka, Payne and Almén 2023, pp. 139–140).
pub fn cadential_resolutions(labels: &[Option<Label>], runs: &LabelRuns) -> Vec<Option<usize>> {
    let label_at = |frame: Option<usize>| frame.and_then(|f| labels.get(f).copied().flatten());
    let resolution = |&(start, end): &(usize, usize)| {
        let six_four = label_at(Some(start)).filter(is_tonic_six_four)?;
        label_at(Some(end)).filter(|after| is_dominant_of(after, &six_four))?;
        let dominant = pitch_class(six_four.bass());
        let is_pedal = label_at(start.checked_sub(1)).is_some_and(|b| pitch_class(b.root) == dominant);
        (!is_pedal).then_some(end)
    };
    runs.spans.iter().map(resolution).collect()
}

/// Reports whether the label is a root-position dominant triad or seventh
/// in the key and tonicization of the six-four.
pub fn is_dominant_of(label: &Label, six_four: &Label) -> bool {
    let is_dominant_quality = matches!(label.quality, Quality::Major | Quality::DominantSeventh);
    let same_place = label.key == six_four.key && label.tonicized == six_four.tonicized;
    let is_on_dominant = label.root == six_four.reference_key().tonic + 1;
    same_place && is_on_dominant && label.inversion == 0 && is_dominant_quality
}

/// Reports whether the lowest note sounding is the six-four's bass, the dominant,
/// both at the frame and where the six-four resolves (`lowest` gives each frame's lowest pitch class).
pub fn is_over_dominant(six_four: &Label, lowest: &[Option<u8>], frame: usize, resolution: usize) -> bool {
    let dominant = Some(pitch_class(six_four.bass()));
    lowest.get(frame) == Some(&dominant) && lowest.get(resolution) == Some(&dominant)
}
