//! The practical verdict on a label's chord where no relation on the whole label makes it right or written
//! differently.
//!
//! Each relation is decided by the two labels and the notes sounding in the score.

use crate::differences::key::split::is_identical_chord;
use crate::equivalence::FrameSounds;
use crate::practical::{Kind, Nature};
use crate::surface::fit::{PcSet, PcWeights, fit};
use crate::surface::split::chord_set;
use harmo::pitch::pitch_class;
use harmo::theory::chord::Quality;
use harmo::theory::label::Label;
use harmo::theory::label::equivalence::{is_dominant, is_leading_tone_family};

/// How a label's chord stands against the expert's, the relations in the order they are tried.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChordVerdict {
    /// The expert's root, quality and inversion.
    Same,
    /// The expert's chord with its root spelled another way, such as C-sharp major for D-flat major.
    Respelled,
    /// The expert's chord over another bass, which is the lowest note sounding, under another, at the frame
    /// or where the reading's label begins. Which note is a chord's bass depends on "metric placement, duration,
    /// and register" (Kostka, Payne and Almén 2023, p. 134), so two readers may take different notes.
    Bass,
    /// The expert's triad with a seventh that sounds somewhere under the reading's label,
    /// or the expert's seventh chord as a triad where the seventh is silent at the frame.
    /// Kostka, Payne and Almén (2023, pp. 219, 247) accept either label
    /// when the seventh takes only part of the chord's duration.
    Seventh,
    /// The dominant against the leading-tone chord of the same tonic. Analysts differ on whether V, V7 and vii°
    /// are told apart, since they share most of their notes and their function (Condit-Schultz et al. 2018,
    /// p. 67; Kostka, Payne and Almén 2023, p. 102).
    Dominant,
    /// The subdominant in root position, with its added sixth sounding, against the seventh chord on the
    /// supertonic in first inversion, or the reverse: the two have the same notes and bass, and Kostka, Payne and
    /// Almén read the chord either way (2023, pp. 240, 419).
    AddedSixth,
    /// Another chord that fits the notes sounding under the two labels at least as well as the expert's, where
    /// the notes around the frame state no chord: there the harmony is implied, and "more than one good solution"
    /// may exist (Kostka, Payne and Almén 2023, pp. 131, 213; Temperley 2001, p. 160).
    /// It must also fit the notes of the expert's whole chord at least as well: a line implies a harmony over a
    /// span, not note by note, and taking one note of an arpeggio or a passing note as a chord of its own is what
    /// Temperley's strong beat rule exists to prevent (2001, p. 160).
    /// Where the place asks for it, the chord must fit the notes sounding at the frame itself as well.
    Implied,
    /// Another chord that fits the notes as well, where the notes state a chord. No source accounts for it:
    /// the fit is that of the surface split, a template match in the manner of Pardo and Birmingham (2002),
    /// and where the notes state a chord the sources read that chord. The chord's root and third must both
    /// sound at the frame.
    Fit,
    Unexplained,
}

impl ChordVerdict {
    /// Returns what the sources say of the difference, or `None` for the expert's chord or an unexplained one.
    pub fn nature(self) -> Option<Nature> {
        match self {
            ChordVerdict::Same | ChordVerdict::Respelled | ChordVerdict::Unexplained => None,
            ChordVerdict::Fit => Some(Nature::Unsourced),
            _ => Some(Nature::Open),
        }
    }

    /// Returns the kind of a label whose key is the expert's and whose chord stands so.
    pub fn kind(self) -> Kind {
        match self {
            ChordVerdict::Same => Kind::SameChord,
            ChordVerdict::Bass => Kind::ChordBass,
            ChordVerdict::Seventh => Kind::ChordSeventh,
            ChordVerdict::Dominant => Kind::ChordDominant,
            ChordVerdict::AddedSixth => Kind::ChordAddedSixth,
            ChordVerdict::Implied => Kind::ChordImplied,
            ChordVerdict::Fit => Kind::ChordFit,
            ChordVerdict::Respelled | ChordVerdict::Unexplained => Kind::UnexplainedChord,
        }
    }
}

/// A frame with what sounds in the piece.
pub struct ChordPlace<'a> {
    pub sounds: &'a FrameSounds,
    pub frame: usize,
    /// Whether another chord must fit the notes sounding at the frame itself, and not only those of the span.
    pub fit_at_frame: bool,
    /// Whether the notes around the frame state no chord, as `thin_texture` finds.
    pub thin: bool,
}

/// A run of frames as (first frame, one past the last frame).
type Span = (usize, usize);

/// Returns how the reading's chord stands against the expert's at the place,
/// given the runs of equal labels of the reading and of the expert that the frame lies in.
pub fn chord_verdict(
    expert: &Label,
    label: &Label,
    place: &ChordPlace,
    [reading_run, expert_run]: [Span; 2],
) -> ChordVerdict {
    if is_identical_chord(expert, label) {
        return ChordVerdict::Same;
    }
    let is_bass_heard = place.is_lowest_at(label, place.frame) || place.is_lowest_at(label, reading_run.0);
    let is_same_root = pitch_class(expert.root) == pitch_class(label.root);
    let shared = (reading_run.0.max(expert_run.0), reading_run.1.min(expert_run.1));
    if is_same_root && expert.quality == label.quality && expert.inversion == label.inversion {
        ChordVerdict::Respelled
    } else if !is_bass_heard && pitch_class(expert.bass()) != pitch_class(label.bass()) {
        ChordVerdict::Unexplained
    } else if is_same_root && expert.quality == label.quality {
        ChordVerdict::Bass
    } else if is_same_root && is_triad_and_seventh(expert, label) {
        verdict_if(place.allows_seventh(label, expert, reading_run), ChordVerdict::Seventh)
    } else if is_dominant_pair(expert, label) {
        ChordVerdict::Dominant
    } else if is_added_sixth_pair(expert, label) {
        verdict_if(place.sounds_added_sixth(expert, label), ChordVerdict::AddedSixth)
    } else {
        let at_frame = (place.frame, place.frame + 1);
        let fits_now = !place.fit_at_frame || place.fits_as_well(label, expert, at_frame);
        let fits = fits_now && place.fits_as_well(label, expert, shared);
        if place.thin {
            verdict_if(fits && place.fits_as_well(label, expert, expert_run), ChordVerdict::Implied)
        } else {
            verdict_if(fits && place.sounds_root_and_third(label), ChordVerdict::Fit)
        }
    }
}

/// Reports whether the verdict on the label's chord may rest on how well it fits the notes sounding under both labels: where no
/// other relation joins the two chords.
pub fn rests_on_fit(expert: &Label, label: &Label) -> bool {
    let is_same_root = pitch_class(expert.root) == pitch_class(label.root);
    let is_one_chord = expert.quality == label.quality || is_triad_and_seventh(expert, label);
    !is_identical_chord(expert, label)
        && !(is_same_root && is_one_chord)
        && !is_dominant_pair(expert, label)
        && !is_added_sixth_pair(expert, label)
}

fn verdict_if(holds: bool, verdict: ChordVerdict) -> ChordVerdict {
    if holds { verdict } else { ChordVerdict::Unexplained }
}

fn is_triad_and_seventh(a: &Label, b: &Label) -> bool {
    a.quality.triad() == Some(b.quality) || b.quality.triad() == Some(a.quality)
}

/// Reports whether one label is V or V7 and the other viio, viio7 or viiø7 of the same tonic,
/// whichever key each is written in.
pub fn is_dominant_pair(a: &Label, b: &Label) -> bool {
    let is_pair =
        |dominant: &Label, leading: &Label| is_dominant(dominant) && is_leading_tone_family(leading);
    a.reference_key().tonic == b.reference_key().tonic && (is_pair(a, b) || is_pair(b, a))
}

/// Reports whether one label is the subdominant triad in root position and the other the seventh chord on the
/// supertonic of the same tonic in first inversion, minor or half-diminished, as IV and ii65 or iv and iiø65.
fn is_added_sixth_pair(a: &Label, b: &Label) -> bool {
    let is_pair = |subdominant: &Label, supertonic: &Label| {
        let tonic = subdominant.reference_key().tonic;
        let is_triad = matches!(subdominant.quality, Quality::Major | Quality::Minor);
        let is_seventh = matches!(supertonic.quality, Quality::MinorSeventh | Quality::HalfDiminishedSeventh);
        is_triad
            && subdominant.inversion == 0
            && subdominant.root == tonic - 1
            && is_seventh
            && supertonic.inversion == 1
            && supertonic.root == tonic + 2
            && supertonic.reference_key().tonic == tonic
    };
    is_pair(a, b) || is_pair(b, a)
}

impl ChordPlace<'_> {
    /// Reports whether the label's bass is the lowest note sounding at the frame, under another note unless the
    /// notes around the place state no chord, where a single line may carry the bass.
    fn is_lowest_at(&self, label: &Label, frame: usize) -> bool {
        let is_under_another = self.sounds.sounding[frame].count_ones() >= 2;
        self.sounds.lowest[frame] == Some(pitch_class(label.bass())) && (self.thin || is_under_another)
    }

    /// Reports whether the sixth above the subdominant, which is the supertonic's root, sounds at the frame.
    fn sounds_added_sixth(&self, a: &Label, b: &Label) -> bool {
        let supertonic = if a.inversion == 1 { a } else { b };
        self.sounds.sounding[self.frame] & (1 << pitch_class(supertonic.root)) != 0
    }

    /// Reports whether the label's root and third both sound at the frame.
    fn sounds_root_and_third(&self, label: &Label) -> bool {
        let mut members = label.chord().members().take(2).map(pitch_class);
        let sounding = self.sounds.sounding[self.frame];
        let sounds = |pc: Option<u8>| pc.is_some_and(|pc| sounding & (1 << pc) != 0);
        sounds(members.next()) && sounds(members.next())
    }

    /// Reports whether the notes allow the reading's choice between a triad and its seventh chord:
    /// a seventh that the reading adds sounds somewhere in the reading's run,
    /// and one that it leaves out is silent at the frame.
    fn allows_seventh(&self, label: &Label, expert: &Label, reading_run: Span) -> bool {
        let seventh_of = |l: &Label| l.chord().members().nth(3).map(|tpc| 1u16 << pitch_class(tpc));
        let sounds_at = |frame: usize, bit: u16| self.sounds.sounding[frame] & bit != 0;
        match (seventh_of(label), seventh_of(expert)) {
            (Some(added), None) => (reading_run.0..reading_run.1).any(|frame| sounds_at(frame, added)),
            (None, Some(left_out)) => !sounds_at(self.frame, left_out),
            _ => false,
        }
    }

    /// Reports whether the reading's chord fits the notes sounding in the span
    /// at least as well as the expert's.
    fn fits_as_well(&self, label: &Label, expert: &Label, (start, end): Span) -> bool {
        fits_as_well(label, expert, &frame_weights(&self.sounds.sounding[start..end]))
    }
}

/// Reports whether one label's chord fits the notes at least as well as another's, given for how long each pitch class sounds.
pub fn fits_as_well(label: &Label, other: &Label, weights: &PcWeights) -> bool {
    let fit_of = |l: &Label| fit(chord_set(l), weights);
    weights.iter().sum::<f64>() > 0.0 && fit_of(label) >= fit_of(other) - 1e-9
}

/// Returns how many frames each pitch class sounds in.
fn frame_weights(sounding: &[PcSet]) -> PcWeights {
    let mut weights = [0.0; 12];
    for mask in sounding {
        for (pc, weight) in weights.iter_mut().enumerate() {
            *weight += (mask >> pc & 1) as f64;
        }
    }
    weights
}
