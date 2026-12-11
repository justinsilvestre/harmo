//! Finds pedals: a bass note held or restruck while the harmony above it changes.
//!
//! Kostka, Payne and Almén (2023, ch. 13,
//! "The Pedal Point") describe a pedal point as a tone that begins as a chord tone,
//! becomes a nonchord tone as the harmonies around it change, and ends as a chord tone again,
//! and advise leaving the inversions of the chords above it unmarked (p. 210).
//! Their example writes IV, without a figure, over a held tonic (Example 13-9),
//! which ch. 9 writes as the pedal six-four IV64 (pp. 139–140).

use crate::equivalence::Credit;
use harmo::pitch::pitch_class;
use harmo::score::frames::label_runs;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::is_same_but_inversion;
use harmo::theory::label::matching::is_exact_match;

/// Marks a frame that lies over no pedal.
pub const NO_PEDAL: u32 = u32::MAX;

/// A bass pitch class held or restruck through two or more of the expert's labels.
#[derive(Clone, Copy, Debug)]
pub struct Pedal {
    pub bass: u8,
    /// The expert's labels at the pedal's start and end, where the pedal note is their bass.
    /// Both are `None` over a held bass that every label contains, which is not a pedal point.
    pub chords: [Option<Label>; 2],
    /// Whether some label leaves the held bass out, or the labels are a pedal six-four,
    /// so that the bass is a pedal point and the inversions above it go unmarked.
    pub is_pedal_point: bool,
}

impl Pedal {
    /// Returns how, over this held bass, the label counts as the expert's, the best relation first:
    /// over a pedal point, where the expert names the chord above the pedal as if the pedal were absent,
    /// the label names the same chord in any inversion (notation);
    /// or it is one of the pedal's own chords, named over the whole pedal (an open question of detail);
    /// or, over a held bass that is no pedal point, where the expert writes a chord that contains the bass
    /// in root position without marking the bass, the label names that chord over the held bass (no source).
    pub fn credit(&self, label: &Label, truth: &Label) -> Option<Credit> {
        let is_above_pedal = pitch_class(truth.bass()) != self.bass && is_same_but_inversion(label, truth);
        let is_unmarked_over_bass = truth.inversion == 0 && pitch_class(label.bass()) == self.bass;
        let is_pedal_chord = self.chords.iter().flatten().any(|c| is_exact_match(label, c));
        if is_above_pedal && self.is_pedal_point {
            Some(Credit::Pedal)
        } else if is_pedal_chord {
            Some(Credit::PedalChord)
        } else if is_above_pedal && is_unmarked_over_bass {
            Some(Credit::HeldBass)
        } else {
            None
        }
    }
}

/// Finds the held basses: spans over which the lowest pitch class stays the same through two
/// or more of the expert's labels.
/// A held bass is a pedal point where at least one of the labels leaves it out,
/// so that the bass becomes a nonchord tone,
/// or where one chord over the bass returns after six-four chords over it, as in I–IV64–I.
/// Returns each frame's index into the pedals, and the pedals.
pub fn find_pedals(labels: &[Option<Label>], lowest: &[Option<u8>]) -> (Vec<u32>, Vec<Pedal>) {
    let mut pedal_of = vec![NO_PEDAL; labels.len()];
    let mut pedals = Vec::new();
    let mut start = 0;
    for frame in 1..=labels.len() {
        if frame < labels.len() && lowest[frame] == lowest[start] {
            continue;
        }
        if let Some(pedal) = lowest[start].and_then(|pc| pedal(&labels[start..frame], pc)) {
            pedal_of[start..frame].fill(pedals.len() as u32);
            pedals.push(pedal);
        }
        start = frame;
    }
    (pedal_of, pedals)
}

/// Returns the held bass over a span with a single lowest pitch class,
/// if the span has two or more labels.
fn pedal(labels: &[Option<Label>], bass: u8) -> Option<Pedal> {
    let chords: Vec<Label> = label_runs(labels).iter().filter_map(|&(start, _)| labels[start]).collect();
    let has_bass = |label: &Label| label.chord().members().any(|m| pitch_class(m) == bass);
    let is_pedal_point = !chords.iter().all(has_bass) || is_six_four_split(&chords, bass);
    let over_bass =
        |label: Option<&Label>| label.copied().filter(|l| is_pedal_point && pitch_class(l.bass()) == bass);
    let pedal_chords = [over_bass(chords.first()), over_bass(chords.last())];
    (chords.len() >= 2).then_some(Pedal { bass, chords: pedal_chords, is_pedal_point })
}

/// Reports whether the labels over a held bass are a root-position chord,
/// then one or more six-four chords over its root, then the first chord again, as in I–(IV64)–I.
/// Kostka, Payne and Almén (2023, ch. 9, pp. 139–140) call such a chord a pedal six-four,
/// which elaborates the chord around it and is written in parentheses. Their other pedal six-four,
/// V–(I64)–V, is left out,
/// because a tonic six-four over the dominant counts against V only as a cadential six-four,
/// which a six-four after V is not.
fn is_six_four_split(chords: &[Label], bass: u8) -> bool {
    let [first, inner @ .., last] = chords else { return false };
    let is_pedal_six_four = |label: &Label| {
        let is_tonic = label.root == label.reference_key().tonic;
        label.inversion == 2 && pitch_class(label.bass()) == bass && !is_tonic
    };
    let is_outer = first == last && pitch_class(first.bass()) == bass && first.inversion == 0;
    !inner.is_empty() && is_outer && inner.iter().all(is_pedal_six_four)
}
