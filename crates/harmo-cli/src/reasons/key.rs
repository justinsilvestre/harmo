//! Why a chord may be heard in a key, and why not.

use super::Told;
use crate::explain::trace::keys::{outside, raised_in};
use crate::explain::trace::words::{self, Music, listed, listed_or, pitch, pitch_against};
use harmo::account::SignHeard;
use harmo::conditions::{self as c};
use harmo::engine::parents::opens::KeyLetIn;
use harmo::engine::search::listener::keys::{NotCommon, NotInPlay, OtherMode, OutOfPlay, PivotUnborne};
use harmo::rules::grounds::HeardNote;
use harmo::rules::key::sign::{NoSign, Sign};
use harmo::theory::key::Key;
use harmo::theory::label::Label;

/// What lets the key of a new reading in, with what a sign of it was made from, where one did and that is known.
pub fn let_in(why: KeyLetIn, of: &Label, by: (Option<&SignHeard>, Music)) -> Told {
    let key = words::key(of.key);
    match why {
        KeyLetIn::FirstChord => Told::new(
            "first chord",
            format!("this is the first chord of the music, and {key}'s scale holds its notes"),
            c::OPENING_READING,
        ),
        KeyLetIn::Held => Told::new("yes", format!("{key} is the key held"), c::KEY_HELD),
        KeyLetIn::InPlay => Told::new(
            "in a local key",
            format!("the music may be in {key}, beside the key held"),
            c::KEY_HEARD,
        ),
        KeyLetIn::Sign(sign) => by_sign(sign, of, by),
    }
}

fn by_sign(sign: Sign, reading: &Label, (heard, music): (Option<&SignHeard>, Music)) -> Told {
    let key = reading.key;
    let name = words::key(key);
    let from = heard.and_then(|heard| heard.from);
    let held = from.map_or("the key held".to_string(), words::key);
    let foreign: Vec<HeardNote> = heard.iter().flat_map(|heard| heard.found.foreign.iter()).collect();
    let also: Vec<HeardNote> = heard.iter().flat_map(|heard| heard.found.also.iter()).collect();
    let outside = || {
        let outside = from.and_then(|from| outside(&foreign, from, music));
        outside.map_or(String::new(), |outside| format!(". {outside}"))
    };
    let says = match (sign, also.as_slice()) {
        (Sign::Held, _) => return Told::new("yes", format!("{name} is the key held"), c::KEY_HELD),
        (Sign::Opening, _) => {
            format!("no key is held yet, and the chord is the tonic or dominant of {name}")
        }
        (Sign::PointOfModulation, _) => {
            format!("the chord belongs to {name} rather than to {held}{}", outside())
        }
        (Sign::TonicSixFour, [under, .., leading_tone]) => format!(
            "the chord is {name}'s tonic six-four, going to its dominant: over its bass, {}, comes {} at {}{}",
            pitch(under.tpc()),
            pitch_against(leading_tone.tpc(), from.unwrap_or(key)),
            music.place(leading_tone.slice()),
            outside()
        ),
        (Sign::TonicSixFour, _) => {
            format!("the chord is {name}'s tonic six-four, going to its dominant{}", outside())
        }
        (Sign::TonicAfterDominant, _) => {
            // It is heard up to the slice before, where the new chord begins; only its beginning is told.
            let dominant = heard.and_then(|heard| heard.dominant).map_or(String::new(), |before| {
                format!(", {} heard from {}", words::chord(before.chord), music.place(before.start))
            });
            format!("the chord is {name}'s tonic after its dominant{dominant}{}", outside())
        }
        (Sign::CommonChordBeforeAccidental, also) => {
            let note = also.first().map_or(format!("a note that only {name} has follows"), |note| {
                let (note, place) =
                    (pitch_against(note.tpc(), from.unwrap_or(key)), music.place(note.slice()));
                format!("{note}, which only {name} has, sounds at {place}")
            });
            let raised = from.map_or(String::new(), |from| raised_in(reading.chord(), [key, from]));
            format!("the chord is common to {name} and {held}{raised}, and {note}")
        }
        (Sign::AugmentedSixth, _) => {
            format!("the chord is an augmented sixth, leading to the dominant of {name}{}", outside())
        }
    };
    Told::new("by a sign of its key", says, c::of_sign_in_notes(sign))
        .naming(heard.iter().flat_map(|heard| heard.found.notes()), music)
}

/// Why no sign brings a key in from the keys held, or from none.
pub fn no_sign(key: Key, held: &[Key], why: NoSign) -> Told {
    let names: Vec<String> = held.iter().map(|&key| words::key(key)).collect();
    let from = if names.is_empty() { String::new() } else { format!(" from {}", listed_or(&names)) };
    let key = words::key(key);
    let (says, silent) = match why {
        NoSign::NotOpening => {
            (format!("no sign points to {key}: the chord is neither its tonic nor its dominant"), None)
        }
        NoSign::ForeignSilent(member) => {
            let note = pitch(member);
            let says = format!(
                "no sign points to {key}{from}. The chord would be one by its {note}, which {} {}, but that note does not sound here \
                 or within a half note",
                listed(&names),
                if names.len() == 1 { "lacks" } else { "lack" }
            );
            (says, Some(member))
        }
        NoSign::NoneOf => {
            let is_not: Vec<String> =
                Sign::AFTER_A_KEY.iter().filter_map(|&sign| missing_sign(sign, &key)).collect();
            let signs = listed_or(&is_not);
            (
                format!(
                    "no sign points to {key}{from}. Such a sign would be {signs}, and this chord is none of these"
                ),
                None,
            )
        }
    };
    Told::new(format!("no sign of {key}"), says, c::of_no_sign(why)).lacking(silent.into_iter().collect())
}

/// A sign of a key that was looked for beside a key held, as a noun phrase.
fn missing_sign(sign: Sign, key: &str) -> Option<String> {
    Some(match sign {
        Sign::Held | Sign::Opening => return None,
        Sign::PointOfModulation => format!("a chord of {key} rather than of the key held"),
        Sign::TonicSixFour => format!("{key}'s tonic six-four going to its dominant"),
        Sign::TonicAfterDominant => format!("{key}'s tonic after its dominant"),
        Sign::CommonChordBeforeAccidental => {
            format!("a chord of both keys followed within a half note by a note that only {key} has")
        }
        Sign::AugmentedSixth => format!("an augmented sixth leading to {key}'s dominant"),
    })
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
                    "{outside}, heard at {place}, lies outside {name}, and nothing has settled the key as {name}"
                ),
                condition,
            )
            .naming([note], music)
        }
        OutOfPlay::NotInPlay(not) => {
            let third = not.other_mode.and_then(|other| other.third).map(|third| third.note);
            Told::new(format!("the music is not in {name}"), not_in_play(not, &name, music), condition)
                .naming(third, music)
        }
        OutOfPlay::PivotUnborne(PivotUnborne { named, chord }) => {
            let named = words::key(named);
            let says = format!(
                "{} heard from {} was named in {named} before anything pointed to that key. Nothing has pointed to it since, and now \
                 a chord in another key begins",
                words::chord(chord.chord),
                music.place(chord.start)
            );
            Told::new(format!("no sign of {named} followed"), says, condition)
        }
    }
}

/// By what a key is none of those in force.
fn not_in_play(not: NotInPlay, name: &str, music: Music) -> String {
    let mut locals: Vec<String> = Vec::new();
    for local in not.locals.each().filter_map(|(key, _)| key).map(words::key) {
        if !locals.contains(&local) {
            locals.push(local);
        }
    }
    let beside = match locals.is_empty() {
        true => String::new(),
        false => format!(", with {} possible beside it", listed_or(&locals)),
    };
    let mut says = format!("the key here is {}{beside}, not {name}", words::key(not.held));
    if not.ended {
        says += &format!(". {name} was possible only until this chord began");
    }
    if let Some(OtherMode { in_play, third }) = not.other_mode {
        let third = third.map_or(String::new(), |third| {
            format!(
                ", since its third, {}, was the last heard, at {}",
                pitch_against(third.note.tpc(), in_play),
                music.place(third.note.slice())
            )
        });
        says += &format!(". On that tonic the mode is that of {}{third}", words::key(in_play));
    }
    // A chord may be named in a key ahead of a sign of it, where both keys have the chord.
    let ahead = not.not_common.map(|why| match why {
        NotCommon::NotInKey => format!("{name}'s own scale does not have the chord"),
        NotCommon::NotInHeld => format!("{} does not have the chord", words::key(not.held)),
        NotCommon::NothingAhead => format!("no note that only {name} has follows within a half note"),
    });
    says + &ahead.map_or(String::new(), |why| {
        format!(". Nor may the chord be named in {name} before that key is reached, as {why}")
    })
}
