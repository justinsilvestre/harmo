//! That what a trace says of chords and keys is so: each chord it tells is compared with the notes at the places it names.

use super::{FIXTURES, cases, searched};
use harmo::account::ChordAccounts;
use harmo::engine::key::account::{By, KeyAccounts, KeyEvent, Stands};
use harmo::engine::search::taken::SlicesAgain;
use harmo::heard::Heard;
use harmo::pitch::Tpc;
use harmo::rules::grounds::{ChordHeld, HeardNotes};
use harmo::rules::key::in_play::Signed;
use harmo::theory::chord::{Chord, QUALITIES, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_cli::explain::trace::Trace;
use harmo_cli::explain::trace::keys::{came, key_told};
use harmo_cli::explain::trace::words::{self, Music};

/// Runs `check` on the lines of the trace of each reading of the fixtures' moments, and of its chord named in each key a fifth or
/// two away.
fn for_each_trace(mut check: impl FnMut(Vec<String>, Music)) {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let music = Music { score: &score, slices: &search.slices };
        for (at, label) in cases(&search).into_iter().step_by(2) {
            for shift in [0, 1, -2] {
                let key = Key::new(label.key.tonic + shift, label.key.mode);
                let tonicized = label.tonicized.filter(|_| shift == 0);
                let reading = Label::new(key, tonicized, label.chord(), label.bass());
                check(Trace::of((&score, &search), at, (&[], reading)).lines, music);
            }
        }
    }
}

fn sounds(music: Music, tpc: Tpc, (from, until): (usize, usize)) -> bool {
    music.slices[from..=until].iter().any(|slice| slice.notes.iter().any(|note| note.tpc == tpc))
}

/// The first chord that a text says was heard at a place or over a span, with the text after its name.
fn chord_named(text: &str) -> Option<(Chord, &str)> {
    let chords =
        (-15..=20).flat_map(|root| QUALITIES.into_iter().map(move |quality| Chord { root, quality }));
    let names = chords.flat_map(|chord| ["heard from ", "heard at "].map(|how| (chord, how)));
    let found = names.filter_map(|(chord, how)| {
        let name = format!("{} ", words::chord(chord));
        let at = text.find(&format!("{name}{how}"))?;
        Some((at, chord, at + name.len()))
    });
    found.min_by_key(|(at, ..)| *at).map(|(_, chord, end)| (chord, &text[end..]))
}

/// The slice of the place with which a text begins, with the text after it.
fn place_told<'a>(text: &'a str, places: &[String]) -> (usize, &'a str) {
    let begins = places.iter().enumerate().filter(|(_, place)| text.starts_with(*place));
    let (slice, place) =
        begins.max_by_key(|(_, place)| place.len()).unwrap_or_else(|| panic!("no place: {text}"));
    (slice, &text[place.len()..])
}

#[test]
fn each_chord_told_over_a_span_has_the_notes_there_that_the_trace_says() {
    let mut told = 0;
    for_each_trace(|lines, music| {
        let places: Vec<String> = (0..music.slices.len()).map(|slice| music.place(slice)).collect();
        for line in lines {
            let mut rest = line.as_str();
            while let Some((chord, after)) = chord_named(rest) {
                rest = after;
                let (from, until, after) = match after.strip_prefix("heard from ") {
                    Some(span) => {
                        let (from, after) = place_told(span, &places);
                        let (until, after) = place_told(after.strip_prefix(" to ").unwrap(), &places);
                        (from, until, after)
                    }
                    None => {
                        let (at, after) = place_told(after.strip_prefix("heard at ").unwrap(), &places);
                        (at, at, after)
                    }
                };
                let sound: Vec<String> = (chord.members())
                    .filter(|&tpc| sounds(music, tpc, (from, until)))
                    .map(words::pitch)
                    .collect();
                let says = match sound.len() == chord.members().count() {
                    true => !after.starts_with(" (of its notes"),
                    false if sound.is_empty() => after.starts_with(" (none of its notes"),
                    false => {
                        after.starts_with(&format!(" (of its notes only {} sound", words::listed(&sound)))
                    }
                };
                assert!(says, "{} sound of {}: {line}", sound.join(" "), words::chord(chord));
                told += 1;
            }
        }
    });
    assert!(told > 0);
}

#[test]
fn a_key_in_play_is_told_by_an_event_of_its_kind_heard_by_then() {
    let mut told = 0;
    for fixture in FIXTURES {
        let (_, search) = searched(fixture);
        let offers = &search.config.offers;
        let keys = KeyAccounts::new(&search.analysis.layers, &search.slices);
        let again =
            SlicesAgain::new(&search.analysis.layers, &search.slices, (&search.rules, &offers.engine));
        for (at, reading) in cases(&search) {
            let heard = Heard::at(&search.analysis, &search.slices, at, offers.offer_lag);
            let account = ChordAccounts::new(&heard, offers, (&keys, &again)).of(reading).unwrap();
            let last = account.given.iter().map(|&id| keys.slice_of(id)).max();
            for standing in keys.of(&account.given, reading.key.tonic).unwrap() {
                let Some((_, stands)) = standing.stands else { continue };
                assert!(!standing.latest.events.is_empty(), "how the key came in");
                for event in standing.latest.events.iter() {
                    let kind = match event.by {
                        By::Start => Stands::Opening,
                        By::Sign(..) => Stands::Local,
                        _ => Stands::Established,
                    };
                    assert_eq!((kind, event.key.tonic), (stands, reading.key.tonic));
                    assert!(Some(event.at) <= last);
                    told += 1;
                }
            }
        }
    }
    assert!(told > 0);
}

/// How the trace tells an applied chord that brings in F minor beside C major, heard at the start of the cadence fixture,
/// whose first slice has the notes of a C major triad.
#[test]
fn a_sign_in_a_chord_that_does_not_sound_in_full_says_which_of_its_notes_do() {
    let (score, search) = searched(FIXTURES[0]);
    let music = Music { score: &score, slices: &search.slices };
    let chord = Chord { root: 0, quality: Quality::DominantSeventh };
    let event = KeyEvent {
        at: 0,
        key: Key::new(-1, Mode::Minor),
        held: Key::new(0, Mode::Major),
        heard: Some(ChordHeld { chord, start: 0 }),
        by: By::Sign(Signed::Applied(HeardNotes::default()), None),
    };
    let (told, _) = came(&event, music);
    assert!(told.contains("(C–E–G–B♭, of its notes only"), "{told}");
}

#[test]
fn a_key_is_said_to_have_stood_already_only_where_an_interpretation_came_to_it_earlier() {
    let mut said = [0, 0];
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let music = Music { score: &score, slices: &search.slices };
        let offers = &search.config.offers;
        let keys = KeyAccounts::new(&search.analysis.layers, &search.slices);
        let again =
            SlicesAgain::new(&search.analysis.layers, &search.slices, (&search.rules, &offers.engine));
        for (at, reading) in cases(&search) {
            let heard = Heard::at(&search.analysis, &search.slices, at, offers.offer_lag);
            let account = ChordAccounts::new(&heard, offers, (&keys, &again)).of(reading).unwrap();
            let Some(told) = key_told(&account, (&keys, "this reading"), music).unwrap() else {
                continue;
            };
            let standings = keys.of(&account.given, reading.key.tonic).unwrap();
            let events = || standings.iter().flat_map(|standing| standing.latest.events.iter().map(|e| e.at));
            let is_earlier = standings.iter().any(|standing| standing.latest.stood_before)
                || events().min() < events().max();
            let says_so = told.to_lowercase().contains("for others the key was possible before")
                || told.to_lowercase().contains("for others it was the key before");
            assert!(is_earlier || !says_so, "{fixture} at slice {at}: {told}");
            said[usize::from(says_so)] += 1;
        }
    }
    assert!(said.iter().all(|&count| count > 0), "{said:?}");
}
