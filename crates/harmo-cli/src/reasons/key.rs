//! Why a chord may be heard in a key, and why not.

use super::Told;
use crate::explain::trace::words::{self, Music, listed_or, none_of, pitch_against};
use harmo::conditions::{self as c};
use harmo::engine::parents::opens::{KeptOut, KeyLetIn};
use harmo::engine::search::listener::keys::{NotCommon, NotInPlay, OtherMode, OutOfPlay, PivotUnborne};
use harmo::rules::key::sign::{Sign, SignTest};
use harmo::theory::key::Key;

/// What lets the key of a new reading in.
pub fn let_in(why: KeyLetIn, key: Key) -> Told {
    let key = words::key(key);
    match why {
        KeyLetIn::FirstChord => Told::new(
            "first chord",
            format!("{key}'s scale holds the notes of the first chord"),
            c::OPENING_READING,
        ),
        KeyLetIn::Held => Told::new("yes", format!("{key} is the key held"), c::KEY_HELD),
        KeyLetIn::InPlay => {
            Told::new("in a local key", format!("{key} is possible beside the key held"), c::KEY_HEARD)
        }
        KeyLetIn::Sign(sign) => by_sign(sign, &key),
    }
}

fn by_sign(sign: Sign, key: &str) -> Told {
    let sign_of = |says: String, test| Told::new("by a sign of its key", says, c::of_sign_test(test));
    match sign {
        Sign::Held => Told::new("yes", format!("{key} is the key held"), c::KEY_HELD),
        Sign::Opening => sign_of(
            format!("no key is held yet, and the chord is the tonic or dominant of {key}"),
            SignTest::Opening,
        ),
        Sign::PointOfModulation => sign_of(
            format!("the chord belongs to {key} rather than to the key held"),
            SignTest::PointOfModulation,
        ),
        Sign::TonicSixFour => sign_of(
            format!("the chord is {key}'s tonic six-four, going to its dominant"),
            SignTest::TonicSixFour,
        ),
        Sign::TonicAfterDominant => {
            sign_of(format!("the chord is {key}'s tonic after its dominant"), SignTest::TonicAfterDominant)
        }
        Sign::CommonChordBeforeAccidental => sign_of(
            format!("the chord is common to {key} and the key held, and a note that only {key} has follows"),
            SignTest::CommonChordBeforeAccidental,
        ),
        Sign::AugmentedSixth => sign_of(
            format!("the chord is an augmented sixth, leading to the dominant of {key}"),
            SignTest::AugmentedSixth,
        ),
    }
}

/// Why no sign brings a key in from a key held, or from none: the tests of one that fail.
pub fn no_sign(key: Key, held: &[Key], tests: &[(SignTest, bool)]) -> Told {
    let from = match held {
        [] => String::new(),
        held => format!(" from {}", listed_or(&held.iter().map(|&key| words::key(key)).collect::<Vec<_>>())),
    };
    let key = words::key(key);
    let failed: Vec<SignTest> = tests.iter().filter(|(_, passed)| !passed).map(|(test, _)| *test).collect();
    let is_not: Vec<String> = failed.iter().map(|test| missing_sign(*test, &key)).collect();
    // Where the chord's foreign notes are silent, no other sign is looked for.
    let says = match failed.contains(&SignTest::ForeignSounds) {
        true => format!(
            "no sign points to {key}{from}: the chord has notes foreign to the key held, and they do not all sound"
        ),
        false => format!("no sign points to {key}{from}: the chord is {}", none_of(&is_not)),
    };
    // Every reading that an interpretation can't enter by a sign has failed one test at least.
    let condition = failed.first().map_or(c::of_kept_out(KeptOut::NoSign), |&test| c::of_sign_test(test));
    Told::new(format!("no sign of {key}"), says, condition)
}

/// The sign that a test looks for, as a noun phrase.
fn missing_sign(test: SignTest, key: &str) -> String {
    match test {
        SignTest::Opening => format!("{key}'s tonic or dominant"),
        SignTest::ForeignSounds => "one whose notes foreign to the key held all sound".to_string(),
        SignTest::PointOfModulation => format!("a chord of {key} rather than of the key held"),
        SignTest::TonicSixFour => format!("{key}'s tonic six-four going to its dominant"),
        SignTest::TonicAfterDominant => format!("{key}'s tonic after its dominant"),
        SignTest::CommonChordBeforeAccidental => {
            format!("a chord of both keys followed within a half note by a note that only {key} has")
        }
        SignTest::AugmentedSixth => format!("an augmented sixth leading to {key}'s dominant"),
    }
}

/// Why an interpretation is dropped by the key it names its chord in.
pub fn out_of_play(why: OutOfPlay, key: Key, music: Music) -> Told {
    let name = words::key(key);
    let condition = c::of_out_of_play(why);
    match why {
        OutOfPlay::OpeningKeyLacks(note) => {
            let outside = pitch_against(note.tpc(), key);
            let place = music.place(note.slice());
            Told::new(
                format!("{name} lacks a note heard"),
                format!(
                    "{outside}, heard at {place}, lies outside {name}, and no sign has settled the key yet"
                ),
                condition,
            )
            .naming([note], music)
        }
        OutOfPlay::NotInPlay(not) => {
            let third = not.other_mode.and_then(|other| other.third).map(|third| third.note);
            Told::new(format!("{name} is not in force"), not_in_play(not, &name, music), condition)
                .naming(third, music)
        }
        OutOfPlay::PivotUnborne(PivotUnborne { named, chord }) => {
            let named = words::key(named);
            let says = format!(
                "{} heard from {} was named in {named} ahead of a sign of it, and a chord in another key begins before one came",
                words::chord(chord.chord),
                music.place(chord.start)
            );
            Told::new(format!("no sign of {named} followed"), says, condition)
        }
    }
}

/// By what a key is none of those in force.
fn not_in_play(not: NotInPlay, name: &str, music: Music) -> String {
    let locals = not.locals.each().filter_map(|(key, _)| key).map(words::key);
    let mut others = vec![format!("the key held ({})", words::key(not.held))];
    for local in locals.map(|local| format!("the local key {local}")) {
        if !others.contains(&local) {
            others.push(local);
        }
    }
    let mut says = format!("{name} is {}", none_of(&others));
    if not.ended {
        says += ", and was a local key only until this chord began";
    }
    if let Some(OtherMode { in_play, third }) = not.other_mode {
        let third = third.map_or(String::new(), |third| {
            format!(
                ", whose third, {}, was heard last, at {}",
                pitch_against(third.note.tpc(), in_play),
                music.place(third.note.slice())
            )
        });
        says += &format!("; its other mode, {}, is in force{third}", words::key(in_play));
    }
    // A chord may be named in a key ahead of a sign of it, where both keys have the chord.
    let ahead = not.not_common.map(|why| match why {
        NotCommon::NotInKey => format!("{name}'s own scale does not have the chord"),
        NotCommon::NotInHeld => format!("{} does not have the chord", words::key(not.held)),
        NotCommon::NothingAhead => format!("no note that only {name} has follows within a half note"),
    });
    says + &ahead.map_or(String::new(), |why| {
        format!("; nor is this a common chord ahead of a sign of {name}, as {why}")
    })
}
