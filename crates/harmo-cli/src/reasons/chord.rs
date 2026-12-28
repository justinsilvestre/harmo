//! Why the notes suggest a chord or don't, why it begins after the chord before or doesn't, and why the notes rule it out.

use super::{Told, placed, struck_at};
use crate::explain::trace::keys::chord_from;
use crate::explain::trace::words::{self, Music, listed, pitch, pitch_against};
use harmo::account::{Lost, Suggested};
use harmo::conditions::{self as c, Condition};
use harmo::engine::parents::opens::{GivesWay, KeptOut};
use harmo::engine::search::decisions::DropReason;
use harmo::engine::search::listener::opening::OutOfOpening;
use harmo::memory::key::play::by_all::SettledWith;
use harmo::rules::chord::condition::RuledBy;
use harmo::rules::chord::condition::change::{Away, ChordStated};
use harmo::rules::chord::condition::stated::{Missing, Unstated, heard_ahead_to};
use harmo::rules::chord::condition::unresolved::{NoKind, NoteOutside};
use harmo::rules::chord::proposal::Unproposed;
use harmo::rules::grounds::{ChordHeld, HeardNote, NoteInLine};
use harmo::theory::chord::Chord;
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// Why the notes suggest a chord: the notes by which each rule does, with the rule's id.
pub fn suggested(by: &Suggested, music: Music) -> Told {
    // Where several rules suggest it, the notes of it that sound are the plainest reason.
    let plainest = by.iter().find(|(id, _)| *id == "chord.propose_templates").or(by.first());
    let Some((id, by)) = plainest else {
        return Told::new("yes", "the notes suggest it", c::of_proposers(&[]));
    };
    let mut names: Vec<String> = Vec::new();
    let mut moves: Vec<String> = Vec::new();
    // Only the notes of the chord are told: a voice may also move to a note outside it.
    for note in by.notes.iter() {
        let name = pitch(note.tpc());
        let Some(step) = by.moves.iter().find(|step| step.to == note) else {
            if !names.contains(&name) {
                names.push(name);
            }
            continue;
        };
        let from = pitch(step.from.tpc());
        let line = |note: HeardNote| (note.note(music.slices).part, note.note(music.slices).voice);
        let place = music.place(note.slice());
        // The rule takes the nearest note struck as this one stops, in whichever voice it is.
        moves.push(match line(step.from) == line(note) {
            true => format!("{from} moves to {name} at {place}"),
            false => format!("{from} is followed by {name} in another voice at {place}"),
        });
    }
    let sounding = match names.as_slice() {
        [] => String::new(),
        [one] => format!("{one} is one of its notes"),
        several => format!("{} are among its notes", listed(several)),
    };
    let says = match (names.is_empty(), moves.as_slice()) {
        _ if *id == "chord.propose_cadential_dominant" => {
            format!("{} sound, a six-four that may delay the dominant on its bass", listed(&names))
        }
        (true, []) => "the notes suggest it".to_string(),
        (false, []) => sounding,
        (true, moves) => format!("its notes are reached by step: {}", listed(moves)),
        (false, [one]) => format!("{sounding}, and another is reached by step: {one}"),
        (false, moves) => format!("{sounding}, and others are reached by step: {}", listed(moves)),
    };
    let steps = by.moves.iter().filter(|step| by.notes.iter().any(|note| note == step.to));
    let named = steps.map(|step| step.from).chain(by.notes.iter());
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
    for reason in
        missed.iter().filter_map(|(_, tests)| tests.first()).map(|test| unproposed(test, (chord, &heard)))
    {
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    let says = format!("the notes do not suggest {}: {}", words::chord(chord), reasons.join(", and "));
    let silent =
        chord.members().filter(|&member| !music.slices[at].notes.iter().any(|note| note.tpc == member));
    Told::new(short, says, c::CHORD_PROPOSED).naming_all(at, music).lacking(silent.collect())
}

fn unproposed(test: &Unproposed, (chord, heard): (Chord, &[String])) -> String {
    match test {
        Unproposed::TooFewPitches { needed, .. } => {
            let must = if *needed == 1 { "one must" } else { "two must" };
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
        Unproposed::ResolvesElsewhere { notes } => {
            let [bass, above @ ..] = &notes[..] else { return "nothing sounds".to_string() };
            let names =
                |notes: &[HeardNote]| listed(&notes.iter().map(|n| pitch(n.tpc())).collect::<Vec<_>>());
            let is_its = |note: &HeardNote| chord.member_index(note.tpc()).is_some();
            let bass_name = pitch(bass.tpc());
            let moved = format!(
                "once the upper voices have moved by step, {} sound above the bass, {bass_name}",
                if above.is_empty() { "no other notes".to_string() } else { names(above) }
            );
            let its: Vec<HeardNote> = notes.iter().copied().filter(is_its).collect();
            match is_its(bass) {
                false => format!("{moved}, and that bass is none of its notes"),
                true => format!("{moved}, and only {} of these belongs to it, where two must", names(&its)),
            }
        }
    }
}

/// How the chord before a new one gives way at slice `at`, where there is something to tell: the chords that the notes rule out
/// there, where they are known, those of the most interpretations first.
pub fn gives_way(before: GivesWay, (ruled_out, at): (&[Lost], usize), music: Music) -> Option<Told> {
    match before {
        GivesWay::FirstChord | GivesWay::Ends => None,
        GivesWay::Reheard => {
            let short = "in place of a chord ruled out";
            let Some(first) = ruled_out.first() else {
                let says = "it replaces another chord, which the notes rule out here";
                return Some(Told::new(short, says, c::REHEARD));
            };
            let held = |lost: &Lost| ChordHeld { chord: lost.reading.chord(), start: lost.start };
            let mut others: Vec<ChordHeld> = Vec::new();
            for other in ruled_out.iter().map(held).filter(|other| *other != held(first)) {
                if !others.contains(&other) {
                    others.push(other);
                }
            }
            let others = match others.len() {
                0 => String::new(),
                1 => ". In other interpretations it replaces another chord".to_string(),
                more => format!(". In other interpretations it replaces one of {more} other chords"),
            };
            let why = dropped(first.why, (&first.reading, Some(first.start), first.change), at, music);
            let says = format!(
                "it replaces {}. That chord cannot go on here, whatever chord comes next. {}{others}",
                chord_from(held(first), at.saturating_sub(1), music),
                words::capitalized(&why.says)
            );
            Some(Told { notes: why.notes, ..Told::new(short, says, c::REHEARD) })
        }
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
                "the {name} struck at {} is a pedal point under the chord before, and its voice {}. A pedal point ends as a note of \
                 the chord then sounding, and this chord does not have {name}",
                music.place(struck_at(music, line.note).0),
                goes_on(line, music)
            );
            Told::new(format!("the pedal point {name} moves on"), says, condition).naming(line.notes(), music)
        }
    }
}

/// Why an interpretation whose last chord is `reading` is dropped at slice `at`, with the slice where that chord began, and the
/// other chord that rules it out by a change begun before, where these are known.
pub fn dropped(
    why: DropReason,
    (reading, start, change): (&Label, Option<usize>, Option<ChordStated>),
    at: usize,
    music: Music,
) -> Told {
    let condition = c::of_dropped(why);
    // At the opening a chord may be named in another key than the one the interpretation began with.
    let as_named = |held: Key| match held == reading.key {
        true => String::new(),
        false => format!(", though it named this chord in {}", words::key(reading.key)),
    };
    match why {
        DropReason::Chord(by) => ruled((by, reading, start, change), at, condition, music),
        DropReason::Opening(OutOfOpening::OutsideScale(note, held)) => {
            let name = pitch_against(note.tpc(), held);
            let named = as_named(held);
            let held = words::key(held);
            let says = format!(
                "this interpretation began with {held} as its key, and nothing has settled that yet. {name}, sounding here, lies outside \
                 {held}, so the interpretation ends{named}"
            );
            Told::new(format!("{name} is outside {held}"), says, condition).naming([note], music)
        }
        DropReason::Opening(OutOfOpening::SettledElsewhere(settled, held)) => {
            let settled_from = held;
            let (now, held) = (words::key(settled.key), words::key(held));
            let sign = match settled.with {
                SettledWith::Sign { chord, .. } => format!(
                    "{}, coming after its dominant, settles the key as {now}",
                    chord_from(chord, settled.at as usize, music)
                ),
                SettledWith::OpeningTonic => {
                    format!("the key is settled as {now}, on whose tonic the music opened")
                }
            };
            Told::new(
                "another key is confirmed",
                format!(
                    "{sign}. This interpretation had begun with {held} as its key, so it ends{}",
                    as_named(settled_from)
                ),
                condition,
            )
        }
        DropReason::Key(why) => super::key::out_of_play(why, reading.key, music),
    }
}

/// Why the notes rule a chord out at slice `at`.
fn ruled(
    (by, reading, start, before): (RuledBy, &Label, Option<usize>, Option<ChordStated>),
    at: usize,
    condition: Condition,
    music: Music,
) -> Told {
    let told = |short: String, says: String| Told::new(short, says, condition).naming(by.notes(), music);
    let states_another = |says: String| told("the notes state another chord".to_string(), says);
    let this = words::chord(reading.chord());
    match by {
        RuledBy::Unstated(Unstated::Silent { missing, member }) => {
            let its = pitch(member);
            let (name, chord) = match missing {
                Missing::Root => ("root", "a seventh chord"),
                Missing::Seventh => ("seventh", "a seventh chord"),
                Missing::Fifth => ("raised fifth", "an augmented triad"),
                Missing::Altered => ("member", "a chord"),
            };
            // The rule reads the notes a half note ahead too.
            let until = heard_ahead_to(music.slices, at);
            let when =
                start.map_or(format!("by {}", music.place(until)), |start| music.stretch((start, until)));
            Told::new(
                format!("its {name}, {its}, does not sound"),
                format!("its {name}, {its}, does not sound {when}, and {chord} is not heard without it"),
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
            told(format!("{name} does not fit it"), outside(note, &this, music))
        }
        RuledBy::UnansweredAnticipation(note) => {
            let name = pitch(note.line.note.tpc());
            told(format!("{name} anticipates no chord"), outside(note, &this, music))
        }
        RuledBy::ChangeByLeap(change) => states_another(format!(
            "{}. The bass comes there by leap{}, so that chord is no passing or neighbor chord within {this}",
            stated(&change.other, music),
            change.before.map_or(String::new(), |before| format!(", from {}", pitch(before.tpc())))
        )),
        RuledBy::ChangeAfterRest(change) => states_another(format!(
            "{}. The bass enters there after a rest, so that chord is no passing or neighbor chord within {this}",
            stated(&change.other, music)
        )),
        RuledBy::ChangeNotReturned(change) => {
            // Its own notes may sound with one of the other chord, which the rule doesn't take for its return.
            let is_partly_back = matches!(change.away, Away::Lingers(_))
                && music.slices[change.bass.slice()]
                    .notes
                    .iter()
                    .any(|note| reading.chord().member_index_enharmonic(note.tpc).is_some());
            let away = match change.away {
                Away::Stated(other) => {
                    let names: Vec<String> = other.notes.iter().map(|note| pitch(note.tpc())).collect();
                    let is_member =
                        |note: HeardNote| reading.chord().member_index_enharmonic(note.tpc()).is_some();
                    // The notes of a seventh chord without its root state another chord.
                    match other.notes.iter().all(is_member) {
                        true => format!(
                            "{} sound there without its root, {}",
                            listed(&names),
                            pitch(reading.chord().root)
                        ),
                        false => format!("{} sound there instead", listed(&names)),
                    }
                }
                Away::Lingers(note) => {
                    format!(
                        "{} sounds there{}, a note of the other chord and not of this one",
                        pitch(note.tpc()),
                        if is_partly_back { " with it" } else { "" }
                    )
                }
                Away::NothingReturns => "no note sounds there that only this chord has".to_string(),
            };
            let other = before
                .map_or("the notes stated another chord while it went on".to_string(), |other| {
                    stated(&other, music)
                });
            let alone = if is_partly_back { " by itself" } else { "" };
            let which = before.map_or("the other chord".to_string(), |other| words::chord(other.chord));
            if change.change.from_start {
                return states_another(format!(
                    "{other}, just where {this} would begin. The bass then moves on, to {} at {}, before {this} has been heard by \
                     itself",
                    pitch(change.bass.tpc()),
                    music.place(change.bass.slice())
                ));
            }
            states_another(format!(
                "{other}. When the bass moves on, to {} at {}, {this} has not come back{alone}: {away}. So {which} is no passing or neighbor \
                 chord within it",
                pitch(change.bass.tpc()),
                music.place(change.bass.slice())
            ))
        }
    }
}

/// Says that the notes state another chord: "C, E and G at m. 1, beat 2 state the C major triad".
fn stated(other: &ChordStated, music: Music) -> String {
    format!("{} state {}", placed(other.notes.iter(), music), words::chord(other.chord))
}

/// Tells of a note outside a chord by how its line moves, and why that fits no kind of nonchord tone.
fn outside(NoteOutside { line, why, began_in, .. }: NoteOutside, this: &str, music: Music) -> String {
    // The rule may find it held on as the chord begins.
    let (slice, note) = (struck_at(music, line.note).0, line.note.note(music.slices));
    let comes = line.before.map_or("begins after a rest in its own voice".to_string(), |before| {
        format!("comes from {}", pitch(before.tpc()))
    });
    let why = match why {
        NoKind::Leaving => {
            format!(
                "lies outside it. The note {comes} and {}. No kind of nonchord tone that harmo knows does both{}",
                goes_on(line, music),
                match line.before.is_none() && line.next.is_some_and(|next| next.tpc() == line.note.tpc()) {
                    true => ", since it takes an anticipation to be reached from another note",
                    false => "",
                }
            )
        }
        NoKind::StopsAtRest => {
            "lies outside it. It stops where every voice rests, with no chord tone to move to".to_string()
        }
        NoKind::EntersFromRest => {
            "lies outside it. It enters after every voice has rested, with no chord tone before it"
                .to_string()
        }
        NoKind::AnticipationMovedOn => {
            let to = line.next.map_or(String::new(), |next| {
                format!(", to {} at {}", pitch(next.tpc()), music.place(next.slice()))
            });
            format!(
                "lies outside it. A leap leads to that note and another away from it, so the only nonchord tone it can be is \
                 a note of the next chord that comes early. Then the next chord must have come by the time the voice moves on{to}, and \
                 {this} cannot last beyond that"
            )
        }
        NoKind::PedalLeft => format!(
            "lies outside it. It could be a pedal point{}, but its voice {}, and a pedal point ends as a note of the chord then \
             sounding",
            began_in
                .map_or(String::new(), |began| format!(" held since {}", music.place(began.since.slice()))),
            goes_on(line, music)
        ),
    };
    format!("the {} struck at {}{}{why}", pitch(note.tpc), music.place(slice), music.voice(slice, note))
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
