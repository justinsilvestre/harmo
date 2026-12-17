//! How the trace writes places, notes, chords, keys, readings and the conditions it cites.

use harmo::engine::model::Category;
use harmo::engine::search::listener::trace::conditions::{Basis, Condition};
use harmo::output::analysis::reading_output;
use harmo::pitch::{Tpc, tpc_name};
use harmo::score::model::Score;
use harmo::score::slicing::Slice;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// The score and its slices, to name places and notes.
#[derive(Clone, Copy)]
pub struct Music<'a> {
    pub score: &'a Score,
    pub slices: &'a [Slice],
}

impl Music<'_> {
    /// Names the place of a slice as "m. 15, beat 2", beats counted in quarter notes from 1.
    pub fn place(&self, slice: usize) -> String {
        let at = &self.slices[slice];
        let measure = &self.score.measures[at.measure];
        let beat = ((at.start - measure.start + 1.0) * 100.0).round() / 100.0;
        format!("m. {}, beat {beat}", measure.number)
    }

    /// Names the pitches sounding at a slice, lowest first, each once: "G, B, D and F".
    pub fn notes(&self, slice: usize) -> String {
        let mut names: Vec<String> = Vec::new();
        for note in &self.slices[slice].notes {
            let name = pitch(note.tpc);
            if !names.contains(&name) {
                names.push(name);
            }
        }
        match names.len() {
            0 => "no notes".to_string(),
            _ => listed(&names),
        }
    }

    /// Names a slice with the notes sounding there: "m. 15, beat 2, where G, B and D sound".
    pub fn where_sounding(&self, slice: usize) -> String {
        match self.slices[slice].notes.is_empty() {
            true => format!("{}, where nothing sounds", self.place(slice)),
            false => format!("{}, where {} sound", self.place(slice), self.notes(slice)),
        }
    }
}

/// Joins names as "A", "A and B" or "A, B and C".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Names a pitch with its accidentals as signs: "F♯", "B♭".
pub fn pitch(tpc: Tpc) -> String {
    let name = tpc_name(tpc);
    let (letter, accidentals) = name.split_at(1);
    format!("{letter}{}", accidentals.replace('#', "♯").replace('b', "♭"))
}

/// Names a key: "C major", "F♯ minor".
pub fn key(key: Key) -> String {
    let mode = if key.mode == Mode::Major { "major" } else { "minor" };
    format!("{} {mode}", pitch(key.tonic))
}

/// Names a chord: "the D major triad", "the G dominant seventh chord".
pub fn chord(chord: Chord) -> String {
    let kind = match chord.quality {
        Quality::Major => "major triad",
        Quality::Minor => "minor triad",
        Quality::Diminished => "diminished triad",
        Quality::Augmented => "augmented triad",
        Quality::DominantSeventh => "dominant seventh chord",
        Quality::MinorSeventh => "minor seventh chord",
        Quality::MajorSeventh => "major seventh chord",
        Quality::DiminishedSeventh => "diminished seventh chord",
        Quality::HalfDiminishedSeventh => "half-diminished seventh chord",
        Quality::MinorMajorSeventh => "minor-major seventh chord",
        Quality::ItalianSixth => "Italian sixth chord",
        Quality::FrenchSixth => "French sixth chord",
        Quality::GermanSixth => "German sixth chord",
        Quality::Other => "chord",
    };
    format!("the {} {kind}", pitch(chord.root))
}

/// Writes a reading as the explanation names it: "V7 in C".
pub fn reading(label: &Label) -> String {
    let output = reading_output(label, Category::Diatonic);
    format!("{} in {}", output.figure, output.key)
}

/// Writes a reading with its bass: "V65 in C, over B".
pub fn reading_over_bass(label: &Label) -> String {
    format!("{}, over {}", reading(label), pitch(label.bass()))
}

/// Writes a condition's basis and source in parentheses, saying so where the design gives none.
pub fn cited(condition: &Condition) -> String {
    let basis = match condition.basis {
        Basis::Decision(n) => format!("decision {n}"),
        Basis::Principle(n) => format!("principle {n}"),
        Basis::None => "no decision in the design".to_string(),
    };
    let source = condition.source.unwrap_or("no page in the design");
    format!("({basis}; {source})")
}

/// Writes a sentence with its condition: the sentence, the condition's citation, and the code's name last.
pub fn line(sentence: &str, condition: &Condition) -> String {
    format!("{} {}. · {}", sentence.trim_end_matches('.'), cited(condition), condition.code)
}
