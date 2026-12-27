//! Why a chord may be heard in a key, and why not.

use super::Told;
use crate::explain::trace::words::{self, listed_or, none_of};
use harmo::conditions::{self as c};
use harmo::engine::parents::opens::{KeptOut, KeyLetIn};
use harmo::engine::search::listener::keys::OutOfPlay;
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
pub fn out_of_play(why: OutOfPlay, key: Key) -> Told {
    let key = words::key(key);
    let condition = c::of_out_of_play(why);
    match why {
        OutOfPlay::OpeningKeyLacks => Told::new(
            format!("{key} lacks a note heard"),
            format!("{key} lacks a note heard so far, and no sign has settled the key yet"),
            condition,
        ),
        OutOfPlay::NotInPlay => Told::new(
            format!("{key} is not in force"),
            format!("{key} is neither the key held nor a local key beside it there"),
            condition,
        ),
        OutOfPlay::PivotUnborne => Told::new(
            "no sign of its key followed",
            format!(
                "the chord was named in {key} ahead of a sign of it, and a chord in another key begins before one came"
            ),
            condition,
        ),
    }
}
