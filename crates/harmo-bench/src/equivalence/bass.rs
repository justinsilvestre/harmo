//! The bass practice equivalence: two inversions of one chord, where one names the lowest sounding
//! chord tone and the other the chord tone struck at the chord's onset.
//!
//! Kostka, Payne and Almén (2023, p. 134) decide which note is a chord's bass
//! by "metric placement, duration, and register"; see also Caplin (Cadence, pp. 59–60).

use harmo::pitch::pitch_class;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_same_but_inversion, is_tonic_six_four};

/// Marks a pitch class that does not sound in a frame.
pub const SILENT: u8 = u8::MAX;

/// The two candidate basses of one of the expert's labels, as pitch classes,
/// when they differ: the chord tone struck at its onset and the lowest chord tone in its span.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TwoBasses {
    pub struck: u8,
    pub lowest: u8,
}

impl TwoBasses {
    /// Reads the two basses of the label over its span,
    /// given for each frame the lowest MIDI pitch sounding in each pitch class.
    /// Returns `None` when they are the same pitch class or no chord tone sounds.
    pub fn new(label: &Label, lowest_midi: &[[u8; 12]]) -> Option<TwoBasses> {
        let members: Vec<u8> = label.chord().members().map(pitch_class).collect();
        let lowest_member = |frame: &[u8; 12]| {
            let sounding = members.iter().filter(|&&pc| frame[pc as usize] != SILENT);
            sounding.min_by_key(|&&pc| frame[pc as usize]).map(|&pc| (frame[pc as usize], pc))
        };
        let (_, struck) = lowest_member(lowest_midi.first()?)?;
        let (_, lowest) = lowest_midi.iter().filter_map(lowest_member).min_by_key(|&(midi, _)| midi)?;
        (struck != lowest).then_some(TwoBasses { struck, lowest })
    }

    /// Reports whether the label and the expert's name the same chord with one of the two basses each.
    /// A tonic six-four is left out, since it may be cadential,
    /// and reading it as the tonic in another inversion is a different reading.
    pub fn credits(&self, label: &Label, truth: &Label) -> bool {
        let basses = (pitch_class(label.bass()), pitch_class(truth.bass()));
        let takes_both = basses == (self.struck, self.lowest) || basses == (self.lowest, self.struck);
        let has_six_four = is_tonic_six_four(label) || is_tonic_six_four(truth);
        label.inversion != truth.inversion
            && is_same_but_inversion(label, truth)
            && takes_both
            && !has_six_four
    }
}
