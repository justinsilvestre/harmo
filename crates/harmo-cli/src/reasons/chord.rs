//! Why the notes suggest a chord or don't, why it begins after the chord before or doesn't, and why the notes rule it out.

use super::{Told, sounding};
use crate::explain::trace::words::{self, Music, listed, motion, pitch, pitch_against};
use harmo::conditions::{self as c, Condition};
use harmo::engine::parents::opens::{GivesWay, KeptOut};
use harmo::engine::search::decisions::DropReason;
use harmo::engine::search::listener::opening::OutOfOpening;
use harmo::rules::chord::condition::stated::Missing;
use harmo::rules::chord::condition::unresolved::{NoKind, NoteOutside};
use harmo::rules::chord::condition::{Ruled, RuledBy};
use harmo::rules::chord::proposal::Unproposed;
use harmo::theory::label::Label;

/// Why the notes of slice `at` suggest a chord, by the ids of the rules that do.
pub fn suggested(by: &[&str], reading: &Label, at: usize, music: Music) -> Told {
    let condition = c::of_proposers(by);
    let is_ours = |tpc| reading.chord().member_index(tpc).is_some();
    let notes = &music.slices[at].notes;
    let ours: Vec<_> = notes.iter().filter(|note| is_ours(note.tpc)).collect();
    let mut names: Vec<String> = Vec::new();
    for name in ours.iter().map(|note| pitch(note.tpc)) {
        if !names.contains(&name) {
            names.push(name);
        }
    }
    let says = match by {
        ["chord.propose_resolution"] => {
            "on this beat, the upper voices move by step into notes that make it over the bass".to_string()
        }
        _ if names.len() == 1 => format!("{}, one of its notes, sounds alone", names[0]),
        _ => format!("of its notes, {} sound", listed(&names)),
    };
    Told::new("yes", says, condition).naming(ours.iter().map(|note| super::struck_at(music, at, note)))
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
    Told::new(short, says, c::CHORD_PROPOSED).naming(sounding(music, at)).lacking(silent.collect())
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

/// Why a new reading doesn't begin at slice `at` after an interpretation.
pub fn kept_out(why: KeptOut, reading: &Label, at: usize, music: Music) -> Told {
    let key = words::key(reading.key);
    let condition = c::of_kept_out(why);
    match why {
        KeptOut::NotAdmitted => Told::new(
            format!("no way into {key}"),
            format!("its notes do not all lie in {key}'s scale, and it is no chord of the key held either"),
            condition,
        ),
        KeptOut::OutsideFirstScale(note) => {
            let name = pitch_against(music.slices[at].notes[note as usize].tpc, reading.key);
            Told::new(
                format!("{name} is outside {key}"),
                format!("{name}, sounding with the first chord, lies outside {key}"),
                condition,
            )
            .naming([(at, note as usize)])
        }
        KeptOut::NoSign => {
            Told::new(format!("no sign of {key}"), format!("no sign points to {key}"), condition)
        }
        KeptOut::BeginsAgain => Told::new(
            "its chord goes on already",
            "the chord sounds already, so it does not begin again",
            condition,
        ),
        KeptOut::PedalLeft(note) => about(note, at, condition, music, |name| {
            let says = "a pedal point must end with a chord that holds it, and this chord does not";
            (format!("the pedal point {name} moves on"), says.to_string())
        }),
    }
}

/// Why an interpretation whose last chord is `reading` is dropped at slice `at`.
pub fn dropped(why: DropReason, reading: &Label, at: usize, music: Music) -> Told {
    let key = words::key(reading.key);
    let condition = c::of_dropped(why);
    match why {
        DropReason::Chord(by) => ruled(by, reading, at, (condition, music)),
        DropReason::Opening(OutOfOpening::OutsideScale(note)) => {
            let name = pitch_against(music.slices[at].notes[note as usize].tpc, reading.key);
            let says =
                format!("{name} sounds, which lies outside {key}, and no sign has settled the key yet");
            Told::new(format!("{name} is outside {key}"), says, condition).naming([(at, note as usize)])
        }
        DropReason::Opening(OutOfOpening::SettledElsewhere) => Told::new(
            "another key is confirmed",
            format!("a sign settles the key on another than {key}, which was only one of the possible keys"),
            condition,
        ),
        DropReason::Key(why) => super::key::out_of_play(why, reading.key),
    }
}

/// Why the notes rule a chord out at slice `at`.
fn ruled(by: RuledBy, reading: &Label, at: usize, (condition, music): (Condition, Music)) -> Told {
    let member = |place: usize| {
        let member = reading.chord().members().nth(place).unwrap_or(reading.root);
        (pitch(member), member)
    };
    let unstated = |(place, name, chord): (usize, &str, &str)| {
        let (its, member) = member(place);
        Told::new(
            format!("its {name}, {its}, does not sound"),
            format!("its {name}, {its}, has not sounded, and {chord} is not heard until it has"),
            condition,
        )
        .naming(sounding(music, at))
        .lacking(vec![member])
    };
    let outside = |short: &str, says: &str| match by.note {
        Some(note) => about(note, at, condition, music, |name| (format!("{name} {short}"), String::new())),
        None => Told::new("a note does not fit it", says, condition),
    };
    let states_another = |says: &str| {
        let says = format!(
            "the notes state another chord while it goes on, and {says}, so that chord is no passing or neighbor chord within it"
        );
        Told::new("the notes state another chord", says, condition).naming(sounding(music, at))
    };
    match by.ruled {
        Ruled::Unstated(Missing::Root) => unstated((0, "root", "a seventh chord")),
        Ruled::Unstated(Missing::Seventh) => unstated((3, "seventh", "a seventh chord")),
        Ruled::Unstated(Missing::Fifth) => unstated((2, "raised fifth", "an augmented triad")),
        Ruled::Unstated(Missing::Altered) => Told::new(
            "a note of it sounds altered",
            "one of its notes does not sound, and the same letter sounds altered in its place",
            condition,
        )
        .naming(sounding(music, at)),
        Ruled::NoKind => outside("does not fit it", "a note outside it moves as no nonchord tone does"),
        Ruled::UnansweredAnticipation => outside(
            "anticipates no chord",
            "a note outside it, taken as an anticipation, anticipated nothing",
        ),
        Ruled::ChangeByLeap => states_another("the bass comes or leaves by leap"),
        Ruled::ChangeAfterRest => states_another("the bass enters after a rest"),
        Ruled::ChangeNotReturned => states_another("the bass moves on before this chord returns"),
    }
}

/// Tells of a note outside a chord, and how its line moves. `more` gives the short form from the note's name, and what is to be
/// said after the note.
fn about(
    outside: NoteOutside,
    at: usize,
    condition: Condition,
    music: Music,
    more: impl Fn(String) -> (String, String),
) -> Told {
    let onset = outside.onset as usize;
    let line = outside.line(music.slices, at);
    let note = line.note();
    let (short, after) = more(pitch(note.tpc));
    let moves =
        format!("approached {} and left {}", motion(line.approach(), true), motion(line.departure(), false));
    let why = match outside.why {
        NoKind::Leaving => format!("lies outside it and is {moves}, as no nonchord tone is"),
        NoKind::StopsAtRest => {
            "lies outside it and stops where every voice rests, with no chord tone to move to".to_string()
        }
        NoKind::EntersFromRest => {
            "lies outside it and enters after every voice has rested, with no chord tone before it"
                .to_string()
        }
        NoKind::AnticipationMovedOn => {
            format!(
                "lies outside it and was taken as an anticipation, but is {moves} before the chord changes"
            )
        }
        NoKind::PedalLeft => {
            "was held on as a pedal point, but its line leaves it before a chord holds it again".to_string()
        }
    };
    let says = format!(
        "the {} struck at {}, {}, {why}",
        pitch(note.tpc),
        music.place(onset),
        music.voice(onset, &note)
    );
    let says = if after.is_empty() { says } else { format!("{says}; {after}") };
    Told::new(short, says, condition).naming([(onset, outside.note as usize)])
}
