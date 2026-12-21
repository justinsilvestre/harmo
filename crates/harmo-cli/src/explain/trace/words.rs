//! How the trace writes places, notes, chords, keys, readings and the conditions it cites.

use harmo::engine::model::Category;
use harmo::engine::search::listener::trace::conditions::{Basis, Condition};
use harmo::engine::search::listener::trace::{Culprit, Record};
use harmo::output::analysis::reading_output;
use harmo::pitch::{Tpc, tpc_name};
use harmo::rules::chord::condition::unresolved::NoKind;
use harmo::rules::chord::nonchord_tone::{Motion, NonchordKind};
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, SliceNote};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;

/// The score and its slices, to name places and notes.
#[derive(Clone, Copy)]
pub struct Music<'a> {
    pub score: &'a Score,
    pub slices: &'a [Slice],
    /// The readings offered for the moment traced, where the trace has them.
    pub offered: &'a [Label],
    /// The records of the reading's chord in other keys, where the trace has them.
    pub elsewhere: &'a [Record],
}

impl Music<'_> {
    /// Names the place of a slice in the beats of the measure's time signature, counted from 1: "m. 15, beat 2", or
    /// within a beat "the second half of beat 1 in m. 18".
    pub fn place(&self, slice: usize) -> String {
        let at = &self.slices[slice];
        let measure = &self.score.measures[at.measure];
        let beat = beat(at.start - measure.start, harmo::score::meter::beat_length(measure));
        match beat.starts_with("beat ") {
            true => format!("m. {}, {beat}", measure.number),
            false => format!("{beat} in m. {}", measure.number),
        }
    }

    /// Names a half note, the span the engine looks ahead from a chord, in the beats of the measure of a slice where
    /// it is a whole number of them: "a beat" in 2/2, "two beats" in 4/4; "a half note" otherwise.
    pub fn half_note(&self, slice: usize) -> String {
        let measure = &self.score.measures[self.slices[slice].measure];
        let beats = 2.0 / harmo::score::meter::beat_length(measure);
        match beats.round() as i64 {
            _ if (beats - beats.round()).abs() > 1e-6 => "a half note".to_string(),
            1 => "a beat".to_string(),
            2 => "two beats".to_string(),
            3 => "three beats".to_string(),
            4 => "four beats".to_string(),
            _ => "a half note".to_string(),
        }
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
            false => {
                let notes = self.notes(slice);
                let verb = if notes.contains(" and ") { "sound" } else { "sounds" };
                format!("{}, where {notes} {verb}", self.place(slice))
            }
        }
    }
}

/// Writes a position in a measure, `offset` quarter notes from its start, as a musician counts it in beats of
/// `length` quarter notes (a half note in 2/2, a dotted quarter in 6/8): "beat 2", "the second half of beat 1", "the
/// last eighth of beat 2", "the third eighth of beat 1", "the second triplet eighth of beat 3". Where no plain wording
/// fits, the beat is a decimal.
pub fn beat(offset: f64, length: f64) -> String {
    const CLOSE: f64 = 1e-3;
    let index = ((offset + CLOSE) / length).floor();
    let number = index as i64 + 1;
    let within = offset - index * length;
    if within.abs() < CLOSE {
        return format!("beat {number}");
    }
    // A simple beat divides in two, a compound beat (three of its note value) in three; each then in two again,
    // and a simple beat also into triplets.
    let compound = ((length / 1.5).log2() - (length / 1.5).log2().round()).abs() < CLOSE;
    let parts: &[(f64, bool)] = match compound {
        true => &[(3.0, false), (6.0, false), (12.0, false)],
        false => &[(2.0, false), (4.0, false), (3.0, true), (8.0, false), (6.0, true), (16.0, false)],
    };
    for &(count, triplet) in parts {
        let unit = length / count;
        let n = within / unit;
        if (n - n.round()).abs() > CLOSE || unit < 0.125 - CLOSE {
            continue;
        }
        let n = n.round() as usize + 1;
        if count == 2.0 {
            return format!("the second half of beat {number}");
        }
        let Some(value) = note_value(if triplet { unit * 1.5 } else { unit }) else { continue };
        let value = if triplet { format!("triplet {value}") } else { value.to_string() };
        let place = if n == count as usize { "last" } else { ORDINALS[n - 1] };
        return format!("the {place} {value} of beat {number}");
    }
    format!("beat {}", ((number as f64 + within / length) * 100.0).round() / 100.0)
}

const ORDINALS: [&str; 16] = [
    "first",
    "second",
    "third",
    "fourth",
    "fifth",
    "sixth",
    "seventh",
    "eighth",
    "ninth",
    "tenth",
    "eleventh",
    "twelfth",
    "thirteenth",
    "fourteenth",
    "fifteenth",
    "sixteenth",
];

/// Names an undotted note value given in quarter notes.
fn note_value(quarters: f64) -> Option<&'static str> {
    [
        (4.0, "whole note"),
        (2.0, "half note"),
        (1.0, "quarter"),
        (0.5, "eighth"),
        (0.25, "sixteenth"),
        (0.125, "thirty-second"),
    ]
    .iter()
    .find(|(q, _)| (quarters - q).abs() < 1e-3)
    .map(|(_, name)| *name)
}

/// Joins names as "A", "A and B" or "A, B and C".
pub fn listed(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// Joins names as "A", "A or B" or "A, B or C".
pub fn listed_or(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [only] => only.clone(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// Names a pitch with its accidentals as signs: "F♯", "B♭".
pub fn pitch(tpc: Tpc) -> String {
    let name = tpc_name(tpc);
    let (letter, accidentals) = name.split_at(1);
    format!("{letter}{}", accidentals.replace('#', "♯").replace('b', "♭"))
}

/// Names a note heard against a key whose scale lacks it, with its accidental in full: a natural where the key's
/// scale has that letter flat or sharp, "E♮" against B♭ major.
pub fn pitch_against(tpc: Tpc, key: Key) -> String {
    let name = pitch(tpc);
    let altered = [tpc - 7, tpc + 7].into_iter().any(|other| key.is_scale_tone(other));
    match name.chars().count() == 1 && altered {
        true => format!("{name}♮"),
        false => name,
    }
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

/// Writes a reading in prose: "V7 in C major", "vii°6 in F minor", "♭III6 in E♭ major".
pub fn reading(label: &Label) -> String {
    let output = reading_output(label, Category::Diatonic);
    format!("{} in {}", figure(&output.figure), key(label.key))
}

/// Writes a figure with its signs: "o" after a numeral as "°", and "b" or "#" before one as "♭" or "♯".
fn figure(figure: &str) -> String {
    for (short, long) in [("Ger", "German sixth"), ("Fr", "French sixth"), ("It", "Italian sixth")] {
        if let Some(rest) = figure.strip_prefix(short) {
            let applied = rest.find('/').map_or(String::new(), |slash| rest[slash..].to_string());
            return format!("{long}{applied}");
        }
    }
    let chars: Vec<char> = figure.chars().collect();
    let is_numeral = |c: Option<&char>| c.is_some_and(|c| matches!(c, 'i' | 'v' | 'I' | 'V'));
    let mut written = String::new();
    for (i, &c) in chars.iter().enumerate() {
        let before = i.checked_sub(1).and_then(|j| chars.get(j));
        match c {
            'o' if is_numeral(before) => written.push('°'),
            'b' if is_numeral(chars.get(i + 1)) => written.push('♭'),
            '#' if is_numeral(chars.get(i + 1)) => written.push('♯'),
            _ => written.push(c),
        }
    }
    written
}

/// Writes a reading with its bass: "V65 in C, over B".
pub fn reading_over_bass(label: &Label) -> String {
    format!("{}, over {}", reading(label), pitch(label.bass()))
}

/// Writes a condition's rule and source in parentheses: "(the opening-key rule; Temperley 2001, p. 169)", or, for a rule
/// stated as a sentence, "(rule: “a cadence confirms a new key”; Caplin p. 62)".
pub fn cited(condition: &Condition) -> String {
    let source = condition.source.unwrap_or("no page in the design");
    // A rule stated as a sentence is quoted, so that it reads as the rule's name and not as part of the clause.
    match condition.name.strip_prefix("the rule that ") {
        _ if condition.name.is_empty() => format!("({source})"),
        Some(rule) => format!("(rule: \u{201c}{rule}\u{201d}; {source})"),
        None => format!("({}; {source})", condition.name),
    }
}

/// The condition cited by its source alone, for a sentence that already says what its rule requires.
pub fn stated(condition: Condition) -> Condition {
    Condition { name: "", ..condition }
}

/// Writes where a condition stands in the design and the code, for the end of a line: " · decision 4 ·
/// listener::opening". `show_code` keeps only this part of a line, and only under `--code`.
pub fn code(condition: &Condition) -> String {
    match condition.basis {
        Basis::Decision(n) => format!(" · decision {n} · {}", condition.code),
        Basis::Principle(n) => format!(" · principle {n} · {}", condition.code),
        Basis::None => format!(" · {}", condition.code),
    }
}

/// A line as printed: with its decisions and code locations under `--code`, without them otherwise.
pub fn show_code(line: &str, code: bool) -> &str {
    match (code, line.find(" · ")) {
        (false, Some(at)) => &line[..at],
        _ => line,
    }
}

/// Writes a sentence whose condition a reader does not need, the condition's citation going with its decision and code,
/// shown only under `--code`.
pub fn quiet(sentence: &str, condition: &Condition) -> String {
    format!("{}.{}", sentence.trim_end_matches('.'), code(condition))
}

/// Writes a sentence with its condition: the sentence and the condition's citation, then its decision and code.
pub fn line(sentence: &str, condition: &Condition) -> String {
    format!("{} {}.{}", sentence.trim_end_matches('.'), cited(condition), code(condition))
}

/// Names how a line moves to or from a note: "by step up", "by leap down", "after a rest".
pub fn motion(motion: Motion, approach: bool) -> String {
    let way = |n: i8| if n > 0 { "up" } else { "down" };
    match motion {
        Motion::Same => "by the same pitch".to_string(),
        Motion::Step(n) => format!("by step {}", way(n)),
        Motion::Leap(n) => format!("by leap {}", way(n)),
        Motion::Silence if approach => "after a rest".to_string(),
        Motion::Silence => "into a rest".to_string(),
        Motion::Beyond => "not yet heard leaving".to_string(),
    }
}

/// Names a kind of nonchord tone: "passing tone".
pub fn nonchord_kind(kind: NonchordKind) -> &'static str {
    match kind {
        NonchordKind::PassingTone => "passing tone",
        NonchordKind::NeighboringTone => "neighbor tone",
        NonchordKind::Suspension => "suspension",
        NonchordKind::EmbellishedSuspension => "embellished suspension",
        NonchordKind::Retardation => "retardation",
        NonchordKind::Appoggiatura => "appoggiatura",
        NonchordKind::EscapeTone => "escape tone",
        NonchordKind::IncompleteNeighbor => "incomplete neighbor",
        NonchordKind::NeighborGroup => "neighbor group",
        NonchordKind::Anticipation => "anticipation",
        NonchordKind::PedalPoint => "pedal point",
        #[allow(unreachable_patterns)]
        _ => "nonchord tone",
    }
}

impl Music<'_> {
    /// Names where a note sounds in the texture of its slice: "in the bass", "in the top voice", or "in an inner
    /// voice (the second part from the top)".
    pub fn voice(&self, slice: usize, note: &SliceNote) -> String {
        let notes = &self.slices[slice].notes;
        let same = |n: &SliceNote| n.midi == note.midi && n.part == note.part && n.voice == note.voice;
        let place = notes.iter().position(same);
        let ordinal = ["first", "second", "third", "fourth", "fifth", "sixth"];
        let lowest = self.slices.iter().flat_map(|s| s.notes.iter().map(|n| n.part)).max();
        let part = match ordinal.get(note.part as usize) {
            _ if note.part == 0 => "the top part".to_string(),
            _ if Some(note.part) == lowest => "the lowest part".to_string(),
            Some(nth) => format!("the {nth} part from the top"),
            None => format!("part {} from the top", note.part + 1),
        };
        match place {
            Some(0) if notes.len() > 1 => format!("in the bass ({part})"),
            Some(i) if i + 1 == notes.len() && notes.len() > 1 => format!("in the top voice ({part})"),
            Some(_) if notes.len() > 1 => format!("in an inner voice ({part})"),
            _ => format!("in {part}"),
        }
    }

    /// Describes the note that ruled a chord out: which note, where, how its line moves, and why that fits no kind.
    pub fn culprit(&self, culprit: &Culprit) -> String {
        let note = format!(
            "the {} struck at {}, {}",
            pitch(culprit.note.tpc),
            self.place(culprit.onset),
            self.voice(culprit.onset, &culprit.note)
        );
        let moves = format!(
            "approached {} and left {}",
            motion(culprit.approach, true),
            motion(culprit.departure, false)
        );
        match culprit.why {
            NoKind::Leaving => format!("{note}, {moves}: no kind of nonchord tone moves so"),
            NoKind::Resolution(kind, (slice, index)) => {
                let next = &self.slices[slice].notes[index];
                let kind = match nonchord_kind(kind) {
                    kind if kind.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {kind}"),
                    kind => format!("a {kind}"),
                };
                let (next, at) = (pitch(next.tpc), self.place(slice));
                match culprit.departure {
                    Motion::Leap(_) => format!(
                        "{note}, {moves}, fits no kind of nonchord tone: it would be {kind}, but a nonchord tone left \
                         by leap must leap to a note of the chord, or else the line's following note must come back \
                         a step from it, as a melody leaping between two voices does; the {next} it leaps to, at \
                         {at}, is not in the chord, and the line's note after the {next} is not a step from the {}",
                        pitch(culprit.note.tpc)
                    ),
                    _ => format!(
                        "{note}, {moves}, fits no kind of nonchord tone: it would be {kind}, but the note it moves \
                         to, the {next} at {at}, is neither in the chord nor itself a nonchord tone of any kind"
                    ),
                }
            }
            NoKind::StopsAtRest => {
                format!("{note}, stops where every voice rests, with no chord tone to move to")
            }
            NoKind::EntersFromRest => {
                format!("{note}, enters after every voice has rested, with no chord tone before it")
            }
            NoKind::PedalLeft => format!(
                "{note}, was held from a chord it belonged to, as a pedal point is, but its line leaves it before any \
                 chord agrees with it again, and a pedal point ends as a chord tone (KPA p. 210)"
            ),
            NoKind::StruckBass(kind) => format!(
                "{note}, {moves}, would be {}, but it is the bass struck on a beat under other notes, with fewer \
                 than two notes of the chord held over it; a nonchord tone in the bass comes under upper voices that \
                 hold (B&S p. 288), and a bass struck with them begins a chord (KPA pp. 198, 211){}",
                article(nonchord_kind(kind)),
                match kind {
                    NonchordKind::NeighboringTone => {
                        "; nor is it a neighbor chord, since a note struck over it comes by leap, after a rest or against its step \
                         (B&S pp. 329–331)"
                    }
                    _ => "",
                }
            ),
            NoKind::AnticipationAccented { free, at_start } => {
                let kind = if free { "a free anticipation" } else { "an anticipation" };
                let reason = match at_start {
                    true => {
                        "it is struck where the chord begins, and an anticipation sounds while the chord before \
                             it still sounds (KPA p. 208)"
                    }
                    false => {
                        "it falls on a beat no weaker than the note it moves to, and an anticipation comes on \
                              a weaker beat or part of the beat than the tone it anticipates (B&S p. 133)"
                    }
                };
                format!("{note}, {moves}, would be {kind}, but {reason}")
            }
            NoKind::StruckAndStops => format!(
                "{note}, {moves}: its line stops on it, so it is left in no way a nonchord tone is; only a note held \
                 into the chord from before it began may stop so"
            ),
            NoKind::Figure(kind, (slice, index)) => {
                let next = &self.slices[slice].notes[index];
                let kind = match nonchord_kind(kind) {
                    kind if kind.starts_with(['a', 'e', 'i', 'o', 'u']) => format!("an {kind}"),
                    kind => format!("a {kind}"),
                };
                format!(
                    "{note}, {moves}, fits no kind of nonchord tone: it would be {kind}, but it moves to the {} at {}, \
                     itself outside the chord, and an accented nonchord tone other than a passing tone resolves to a \
                     chord tone (B&S p. 285; KPA p. 187)",
                    pitch(next.tpc),
                    self.place(slice)
                )
            }
            NoKind::Unresolved(kind) => match kind {
                Some(kind) => format!(
                    "{note}, {moves}, is {} {} whose resolution the sources place within the chord it embellishes, \
                     and its line has not resolved it while that chord lasted (KPA pp. 195–196; B&S pp. 129, 285)",
                    if nonchord_kind(kind).starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" },
                    nonchord_kind(kind)
                ),
                None => format!(
                    "{note}, {moves}: no kind of nonchord tone moves so, and that chord gave way before its line left it"
                ),
            },
            NoKind::AnticipationMovedOn => {
                format!(
                    "{note}, {moves}, was taken as an anticipation, but moves on before the chord changes"
                )
            }
        }
    }
}

/// Returns a kind's name with its indefinite article.
fn article(kind: &str) -> String {
    match kind.starts_with(['a', 'e', 'i', 'o', 'u']) {
        true => format!("an {kind}"),
        false => format!("a {kind}"),
    }
}

/// The closing line that names the sources the lines cite, each by the short form the citations use, or `None` where
/// they cite none.
pub fn sources_line(lines: &[String]) -> Option<String> {
    use harmo::rules::sources::{
        BURSTEIN_STRAUS_2016, CAPLIN_2024, KOSTKA_PAYNE_ALMEN_2023, SCHULTZ_ET_AL_2018, SOURCES,
        TEMPERLEY_2001, TEMPERLEY_2007,
    };
    let cited = [
        ("KPA", KOSTKA_PAYNE_ALMEN_2023, true),
        ("B&S", BURSTEIN_STRAUS_2016, true),
        ("Caplin", CAPLIN_2024, false),
        ("Temperley 2001", TEMPERLEY_2001, false),
        ("Temperley 2007", TEMPERLEY_2007, false),
        ("Condit-Schultz et al. 2018", SCHULTZ_ET_AL_2018, false),
    ];
    let text = lines.join("\n");
    let named: Vec<String> = (cited.iter())
        .filter(|(short, _, _)| text.contains(&format!("{short} p")) || text.contains(&format!("{short}, p")))
        .filter_map(|(short, id, abbreviated)| {
            let source = SOURCES.iter().find(|s| s.id == *id)?;
            Some(match abbreviated {
                true => format!("{short} = {}", source.reference),
                false => source.reference.to_string(),
            })
        })
        .collect();
    (!named.is_empty()).then(|| format!("Sources: {}", named.join(" ")))
}
