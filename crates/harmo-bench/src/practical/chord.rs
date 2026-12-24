//! The practical verdict on a label's chord where no relation on the whole label makes it right or written
//! differently.
//!
//! Each relation is decided by the two labels and the notes sounding in the score.

use crate::differences::key::split::is_identical_chord;
use crate::equivalence::FrameSounds;
use crate::practical::{Kind, Nature};
use crate::surface::fit::{PcSet, PcWeights, fit};
use crate::surface::split::chord_set;
use harmo::pitch::{Tpc, pitch_class};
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
    /// The expert's triad with a seventh that is heard as one while both name the chord (`is_seventh_heard`),
    /// or the expert's seventh chord as a triad where the seventh is silent at the frame.
    /// Kostka, Payne and Almén (2023, pp. 219, 247) accept either label
    /// when the seventh takes only part of the chord's duration.
    Seventh,
    /// The dominant against the leading-tone chord of the same tonic, where the notes leave the two open. Analysts differ
    /// on whether V, V7 and vii° are told apart, since they share most of their notes and their function (Condit-Schultz
    /// et al. 2018, p. 67; Kostka, Payne and Almén 2023, p. 102). What tells them apart is the dominant's root: what is
    /// literally a vii° triad "implies V65 with a missing root" (Burstein and Straus 2016, p. 299), and V43 and vii°6
    /// "share the same bass" and most of their notes (p. 198). So, under both labels:
    /// - the leading-tone chord is open over the expert's bass where the dominant's root is silent, and its own root and
    ///   any seventh sound;
    /// - the dominant is open, with or without its root, where the notes of the expert's chord that it lacks are silent, or
    ///   where its root sounds at least as long as they do: moving between vii°7 and V7 "usually result[s] from neighbor
    ///   motion in one of the voices" (p. 248). It stands over the expert's bass, or over its own root heard as the bass.
    Dominant,
    /// The subdominant in root position, with its added sixth sounding, against the seventh chord on the
    /// supertonic in first inversion, or the reverse: the two have the same notes and bass, and Kostka, Payne and
    /// Almén read the chord either way (2023, pp. 240, 419).
    AddedSixth,
    /// Another chord that fits the notes as well. No source accounts for it:
    /// the fit is that of the surface split, a template match in the manner of Pardo and Birmingham (2002).
    /// Where the notes state a chord the sources read that chord. Where they state none, the sources leave the harmony
    /// open but don't say that a chord that fits the notes is an answer, and judges mostly found that it is not
    /// (tools/practical/defensible/). The chord's root and third must both sound at the frame.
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
        verdict_if(place.allows_seventh(label, expert, (shared, expert_run)), ChordVerdict::Seventh)
    } else if is_dominant_pair(expert, label) {
        let weights = frame_weights(&place.sounds.sounding[shared.0..shared.1]);
        let is_open = is_over_dominants_bass(label, expert, place.is_lowest_at(label, place.frame))
            && allows_dominant(label, expert, &weights);
        verdict_if(is_open, ChordVerdict::Dominant)
    } else if is_added_sixth_pair(expert, label) {
        verdict_if(place.sounds_added_sixth(expert, label), ChordVerdict::AddedSixth)
    } else {
        let at_frame = (place.frame, place.frame + 1);
        let fits_now = !place.fit_at_frame || place.fits_as_well(label, expert, at_frame);
        let fits = fits_now && place.fits_as_well(label, expert, shared);
        verdict_if(fits && place.sounds.have_root_and_third(label, place.frame), ChordVerdict::Fit)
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

    /// Reports whether the notes allow the reading's choice between a triad and its seventh chord:
    /// a seventh that the reading adds is heard as one in the span that both name the chord over (`is_seventh_heard`),
    /// and one that it leaves out is silent at the frame.
    fn allows_seventh(&self, label: &Label, expert: &Label, (shared, chord): (Span, Span)) -> bool {
        let seventh_of = |l: &Label| l.chord().members().nth(3).map(pitch_class);
        match (seventh_of(label), seventh_of(expert)) {
            (Some(_), None) => self.sounds.is_seventh_heard(label, shared, chord.1),
            (None, Some(left_out)) => self.sounds.sounding[self.frame] & 1 << left_out == 0,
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

/// Reports whether the notes under both labels leave the dominant and the leading-tone chord open, given for how long
/// each pitch class sounds there (`ChordVerdict::Dominant`).
pub fn allows_dominant(label: &Label, expert: &Label, weights: &PcWeights) -> bool {
    let weight = |tpc| weights[pitch_class(tpc) as usize];
    if is_leading_tone_family(label) {
        let seventh = label.chord().members().nth(3);
        let is_stated = weight(label.root) > 0.0 && seventh.is_none_or(|seventh| weight(seventh) > 0.0);
        is_stated && weight(expert.root) == 0.0
    } else {
        let is_foreign = |tpc: &Tpc| !label.chord().members().any(|m| pitch_class(m) == pitch_class(*tpc));
        let foreign = expert.chord().members().filter(is_foreign).map(weight).fold(0.0, f64::max);
        foreign == 0.0 || weight(label.root) >= foreign
    }
}

/// Reports whether the dominant and the leading-tone chord are named over one bass, or the reading names the dominant in root
/// position where `is_lowest` says that its root is the bass heard.
pub fn is_over_dominants_bass(label: &Label, expert: &Label, is_lowest: bool) -> bool {
    let is_root_position = !is_leading_tone_family(label) && label.inversion == 0;
    pitch_class(expert.bass()) == pitch_class(label.bass()) || is_root_position && is_lowest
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
