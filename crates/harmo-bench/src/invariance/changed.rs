//! A score written in another key, or in notes half as long.

use harmo::pitch::Tpc;
use harmo::score::model::{KeySignature, LaterEnding, Measure, Note, Score};

/// How many fifths a piece is moved: a minor third, which changes every note's name and the number of its accidentals.
const FIFTHS: Tpc = 3;

/// Returns the score moved `fifths` fifths up the line of fifths, each note to the nearest octave.
pub fn transposed(score: &Score, fifths: Tpc) -> Score {
    let up = (7 * fifths).rem_euclid(12);
    let semitones = if up > 6 { up - 12 } else { up };
    let note = |n: &Note| Note { tpc: n.tpc + fifths, midi: n.midi + semitones, ..n.clone() };
    let signature = |k: &KeySignature| KeySignature { fifths: k.fifths + fifths, ..*k };
    Score {
        notes: score.notes.iter().map(note).collect(),
        key_signatures: score.key_signatures.iter().map(signature).collect(),
        ..score.clone()
    }
}

/// Returns a transposition by a minor third that brings a score's notes nearer to those of C major, so that it needs no
/// key further along the line of fifths than the piece as written does.
pub fn transposition_towards_c(score: &Score) -> Tpc {
    // The notes of C major lie from F, one fifth below C, to B, five above it: about D on average.
    const MIDDLE: Tpc = 2;
    let from_middle: Tpc = score.notes.iter().map(|note| note.tpc - MIDDLE).sum();
    if from_middle > 0 { -FIFTHS } else { FIFTHS }
}

/// Returns the score written in notes half as long, its metre in beats half as long.
pub fn halved(score: &Score) -> Score {
    let half = |time: f64| time / 2.0;
    let note = |n: &Note| Note { onset: half(n.onset), duration: half(n.duration), ..n.clone() };
    let measure = |m: &Measure| Measure {
        start: half(m.start),
        duration: half(m.duration),
        beat_type: m.beat_type * 2,
        ..m.clone()
    };
    let ending = |e: &LaterEnding| LaterEnding { first_start: half(e.first_start), start: half(e.start) };
    Score {
        notes: score.notes.iter().map(note).collect(),
        measures: score.measures.iter().map(measure).collect(),
        fermata_ends: score.fermata_ends.iter().copied().map(half).collect(),
        key_signatures: (score.key_signatures.iter())
            .map(|k| KeySignature { start: half(k.start), ..*k })
            .collect(),
        later_endings: score.later_endings.iter().map(ending).collect(),
    }
}
