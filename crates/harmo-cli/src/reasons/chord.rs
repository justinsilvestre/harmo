//! Why the notes suggest a chord or don't, why it begins after the chord before or doesn't, and why the notes rule it out.

use super::{Told, placed, struck_at};
use crate::explain::trace::words::{self, Music, listed, pitch, pitch_against};
use harmo::account::Suggested;
use harmo::conditions::{self as c, Condition};
use harmo::engine::parents::opens::{GivesWay, KeptOut};
use harmo::engine::search::decisions::DropReason;
use harmo::engine::search::listener::opening::OutOfOpening;
use harmo::rules::chord::condition::RuledBy;
use harmo::rules::chord::condition::change::{Away, ChordStated};
use harmo::rules::chord::condition::stated::{Missing, Unstated};
use harmo::rules::chord::condition::unresolved::{NoKind, NoteOutside};
use harmo::rules::chord::proposal::Unproposed;
use harmo::rules::grounds::NoteInLine;
use harmo::theory::label::Label;

/// Why the notes of slice `at` suggest a chord: the notes by which each rule does, with the rule's id.
pub fn suggested(by: &Suggested, at: usize, music: Music) -> Told {
    // Where several rules suggest it, the notes of it that sound are the plainest reason.
    let plainest = by.iter().find(|(id, _)| *id == "chord.propose_templates").or(by.first());
    let Some((id, by)) = plainest else {
        return Told::new("yes", "the notes suggest it", c::of_proposers(&[]));
    };
    let mut names: Vec<String> = Vec::new();
    for note in by.notes.iter().filter(|note| note.slice() == at) {
        let name = pitch(note.tpc());
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let mut moves: Vec<String> = Vec::new();
    for step in by.moves.iter() {
        let (from, to) = (pitch(step.from.tpc()), pitch(step.to.tpc()));
        let moved = format!("{from} moves by step to {to} at {}", music.place(step.to.slice()));
        if !moves.contains(&moved) {
            moves.push(moved);
        }
    }
    let says = match (names.as_slice(), moves.as_slice()) {
        (notes, _) if *id == "chord.propose_cadential_dominant" => {
            format!("{} sound, a six-four that may delay the dominant on its bass", listed(notes))
        }
        ([], []) => "the notes suggest it".to_string(),
        ([one], []) => format!("{one} sounds, one of its notes"),
        (several, []) => format!("of its notes, {} sound", listed(several)),
        (_, moves) => format!("above the bass, {}", listed(moves)),
    };
    let named = by.moves.iter().flat_map(|step| [step.from, step.to]).chain(by.notes.iter());
    Told::new("yes", says, c::of_proposers(&[*id])).naming(named, music)
}

/// Why the notes of slice `at` don't suggest a chord: the tests that they fail, by the rule that would suggest it.
pub fn unsuggested(
    missed: &[(&'static str, Vec<Unproposed>)],
    reading: &Label,
    at: usize,
    music: Music,
) -> Told {
    let chord = reading.chord();
    let mut heard: Vec<String> = Vec::new();
    for note in music.slices[at].notes.iter().filter(|note| chord.member_index(note.tpc).is_some()) {
        if !heard.contains(&pitch(note.tpc)) {
            heard.push(pitch(note.tpc));
        }
    }
    let short = match heard.as_slice() {
        [] => "none of its notes sounds".to_string(),
        [one] => format!("only {one} of it sounds"),
        _ => "the notes do not suggest it".to_string(),
    };
    let mut reasons: Vec<String> = Vec::new();
    // The first test that a rule's proposal fails decides.
    for reason in missed.iter().filter_map(|(_, tests)| tests.first()).map(|test| unproposed(*test, &heard)) {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    let says = format!("the notes do not suggest {}: {}", words::chord(chord), reasons.join(", and "));
    let silent =
        chord.members().filter(|&member| !music.slices[at].notes.iter().any(|note| note.tpc == member));
    Told::new(short, says, c::CHORD_PROPOSED).naming_all(at, music).lacking(silent.collect())
}

fn unproposed(test: Unproposed, heard: &[String]) -> String {
    match test {
        Unproposed::TooFewPitches { needed, .. } => {
            let must = if needed == 1 { "one must" } else { "two must" };
            match heard {
                [] => "none of its notes sounds".to_string(),
                [one] => format!("of its notes only {one} sounds, where {must}"),
                several => format!("of its notes only {} sound, where {must}", listed(several)),
            }
        }
        Unproposed::NotOnBeat { .. } => {
            "this is no beat, where the notes that the voices move into would count too".to_string()
        }
        Unproposed::SingleLine => {
            "one pitch sounds alone, with no voices above it to move into the chord".to_string()
        }
        Unproposed::Silent => "nothing sounds".to_string(),
        Unproposed::NothingResolves { at_edge: false } => {
            "no upper voice moves by step within a half note".to_string()
        }
        Unproposed::NothingResolves { at_edge: true } => {
            "the upper voices move by step only as a half note has passed, too late to suggest a chord here"
                .to_string()
        }
        Unproposed::ResolvesElsewhere => {
            "the notes that the upper voices move into do not make it over the bass".to_string()
        }
    }
}

/// How the chord before a new one gives way, where there is something to tell.
pub fn gives_way(before: GivesWay) -> Option<Told> {
    match before {
        GivesWay::FirstChord | GivesWay::Ends => None,
        GivesWay::Reheard => Some(Told::new(
            "in place of a chord ruled out",
            "the notes rule out the chord heard before",
            c::REHEARD,
        )),
    }
}

/// Why a new reading doesn't begin after an interpretation.
pub fn kept_out(why: KeptOut, reading: &Label, music: Music) -> Told {
    let key = words::key(reading.key);
    let condition = c::of_kept_out(why);
    match why {
        KeptOut::NotAdmitted(why) => {
            let outside = why.outside(reading.chord()).map(|note| pitch_against(note, reading.key));
            let outside: Vec<String> = outside.collect();
            let lie = if outside.len() == 1 { "lies" } else { "lie" };
            let says = format!(
                "its {} {lie} outside {key}'s scale, and it is no chord of the key held either",
                listed(&outside)
            );
            Told::new(format!("no way into {key}"), says, condition)
        }
        KeptOut::OutsideFirstScale(note) => {
            let name = pitch_against(note.tpc(), reading.key);
            let says = format!("{name}, sounding with the first chord, lies outside {key}");
            Told::new(format!("{name} is outside {key}"), says, condition).naming([note], music)
        }
        KeptOut::NoSign => {
            Told::new(format!("no sign of {key}"), format!("no sign points to {key}"), condition)
        }
        KeptOut::BeginsAgain => Told::new(
            "its chord goes on already",
            "the chord sounds already, so it does not begin again",
            condition,
        ),
        KeptOut::PedalLeft(line) => {
            let name = pitch(line.note.tpc());
            let says = format!(
                "the {name} struck at {}, a pedal point under the chord before, {}, and this chord does not hold it, as the \
                 chord that ends a pedal point must",
                music.place(struck_at(music, line.note).0),
                goes_on(line, music)
            );
            Told::new(format!("the pedal point {name} moves on"), says, condition).naming(line.notes(), music)
        }
    }
}

/// Why an interpretation whose last chord is `reading` is dropped at slice `at`. `change` is the other chord that rules it out
/// by a change begun before, where that is known.
pub fn dropped(
    why: DropReason,
    (reading, change): (&Label, Option<ChordStated>),
    at: usize,
    music: Music,
) -> Told {
    let key = words::key(reading.key);
    let condition = c::of_dropped(why);
    match why {
        DropReason::Chord(by) => ruled((by, change), at, condition, music),
        DropReason::Opening(OutOfOpening::OutsideScale(note)) => {
            let name = pitch_against(note.tpc(), reading.key);
            let says =
                format!("{name} sounds, which lies outside {key}, and no sign has settled the key yet");
            Told::new(format!("{name} is outside {key}"), says, condition).naming([note], music)
        }
        DropReason::Opening(OutOfOpening::SettledElsewhere(settled)) => Told::new(
            "another key is confirmed",
            format!(
                "a sign settles the key on {}, and {key} was only another of the possible keys",
                words::key(settled.key)
            ),
            condition,
        ),
        DropReason::Key(why) => super::key::out_of_play(why, reading.key, music),
    }
}

/// Why the notes rule a chord out at slice `at`.
fn ruled(
    (by, before): (RuledBy, Option<ChordStated>),
    at: usize,
    condition: Condition,
    music: Music,
) -> Told {
    let told = |short: String, says: String| Told::new(short, says, condition).naming(by.notes(), music);
    let states_another = |says: String| told("the notes state another chord".to_string(), says);
    match by {
        RuledBy::Unstated(Unstated::Silent { missing, member }) => {
            let its = pitch(member);
            let (name, chord) = match missing {
                Missing::Root => ("root", "a seventh chord"),
                Missing::Seventh => ("seventh", "a seventh chord"),
                Missing::Fifth => ("raised fifth", "an augmented triad"),
                Missing::Altered => ("member", "a chord"),
            };
            Told::new(
                format!("its {name}, {its}, does not sound"),
                format!("its {name}, {its}, has not sounded, and {chord} is not heard until it has"),
                condition,
            )
            .naming_all(at, music)
            .lacking(vec![member])
        }
        RuledBy::Unstated(Unstated::Altered { member, by: line }) => {
            let (its, altered) = (pitch(member), pitch(line.note.tpc()));
            told(
                format!("{altered} sounds, not {its}"),
                format!("{altered} sounds at {} in place of its {its}", music.place(line.note.slice())),
            )
            .lacking(vec![member])
        }
        RuledBy::NoKind(note) => {
            let name = pitch(note.line.note.tpc());
            told(format!("{name} does not fit it"), outside(note, music))
        }
        RuledBy::UnansweredAnticipation(note) => {
            let name = pitch(note.line.note.tpc());
            told(format!("{name} anticipates no chord"), outside(note, music))
        }
        RuledBy::ChangeByLeap(change) => states_another(format!(
            "{}, over a bass that comes{} by leap, so that it is no passing or neighbor chord",
            stated(&change.other, music),
            change.before.map_or(String::new(), |before| format!(" from {}", pitch(before.tpc())))
        )),
        RuledBy::ChangeAfterRest(change) => states_another(format!(
            "{}, over a bass that enters after a rest, so that it is no passing or neighbor chord",
            stated(&change.other, music)
        )),
        RuledBy::ChangeNotReturned(change) => {
            let away = match change.away {
                Away::Stated(other) => format!("; there {}", stated(&other, music)),
                Away::Lingers(note) => {
                    format!("; there {}, a note of the other chord, still sounds", pitch(note.tpc()))
                }
                Away::NothingReturns => "; there no note sounds that only this chord has".to_string(),
            };
            let other = before
                .map_or("the notes stated another chord while it went on".to_string(), |other| {
                    stated(&other, music)
                });
            states_another(format!(
                "{other}, and the bass moves on to {} at {} before it returns{away}",
                pitch(change.bass.tpc()),
                music.place(change.bass.slice())
            ))
        }
    }
}

/// Says that the notes state another chord: "C, E and G at m. 1, beat 2 state the C major triad while it goes on".
fn stated(other: &ChordStated, music: Music) -> String {
    format!("{} state {}", placed(other.notes.iter(), music), words::chord(other.chord))
}

/// Tells of a note outside a chord by how its line moves, and why that fits no kind of nonchord tone.
fn outside(NoteOutside { line, why, began_in, .. }: NoteOutside, music: Music) -> String {
    // The rule may find it held on as the chord begins.
    let (slice, note) = (struck_at(music, line.note).0, line.note.note(music.slices));
    let comes = line
        .before
        .map_or("comes after silence".to_string(), |before| format!("comes from {}", pitch(before.tpc())));
    let why = match why {
        NoKind::Leaving => {
            format!("lies outside it, {comes} and {}, as no nonchord tone does", goes_on(line, music))
        }
        NoKind::StopsAtRest => {
            "lies outside it and stops where every voice rests, with no chord tone to move to".to_string()
        }
        NoKind::EntersFromRest => {
            "lies outside it and enters after every voice has rested, with no chord tone before it"
                .to_string()
        }
        NoKind::AnticipationMovedOn => format!(
            "lies outside it and was taken as an anticipation, but {} before the chord changes",
            goes_on(line, music)
        ),
        NoKind::PedalLeft => format!(
            "was held on as a pedal point{}, but {} before a chord holds it again",
            began_in.map_or(String::new(), |began| format!(" since {}", music.place(began.since.slice()))),
            goes_on(line, music)
        ),
    };
    format!("the {} struck at {}, {}, {why}", pitch(note.tpc), music.place(slice), music.voice(slice, note))
}

/// How a line goes on from a note.
fn goes_on(line: NoteInLine, music: Music) -> String {
    match line.next {
        Some(next) if next.tpc() == line.note.tpc() => {
            format!("is struck again at {}", music.place(next.slice()))
        }
        Some(next) => format!("goes on to {} at {}", pitch(next.tpc()), music.place(next.slice())),
        None => "goes on to no other note".to_string(),
    }
}
