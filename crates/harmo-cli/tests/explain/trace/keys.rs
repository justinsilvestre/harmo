//! That what a trace says of the music is so: each chord it tells is compared with the notes at the places it names, and each
//! refusal with what the interpretations held.

use super::{FIXTURES, cases, listener_args, searched};
use harmo::engine::key::account::{By, KeyEvent, Stands};
use harmo::engine::search::listener::trace::Record;
use harmo::pitch::Tpc;
use harmo::rules::grounds::{ChordHeld, HeardNotes};
use harmo::rules::key::in_play::Signed;
use harmo::theory::chord::{Chord, QUALITIES, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_cli::explain::trace::keys::came;
use harmo_cli::explain::trace::steps::lines;
use harmo_cli::explain::trace::words::{self, Music};
use harmo_cli::explain::trace::{Traced, labels_bearing, traced};

/// Runs `check` on the trace of each reading of the fixtures' moments, and of its chord named in each key a fifth or two away.
fn for_each_trace(mut check: impl FnMut(&Traced, Music)) {
    for fixture in FIXTURES {
        let (score, search) = searched(fixture);
        let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
        for (at, label) in cases(&search).into_iter().step_by(2) {
            for shift in [0, 1, -2] {
                let key = Key::new(label.key.tonic + shift, label.key.mode);
                let tonicized = label.tonicized.filter(|_| shift == 0);
                let reading = Label::new(key, tonicized, label.chord(), label.bass());
                check(&traced(&listener_args(), (&score, &search), at, &[reading]).unwrap(), music);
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
    for_each_trace(|traced, music| {
        let places: Vec<String> = (0..music.slices.len()).map(|slice| music.place(slice)).collect();
        for line in lines(traced, music, true) {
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
    for_each_trace(|traced, _| {
        let keys = &traced.record.keys;
        for standings in keys.given.iter().chain(&keys.begun) {
            for standing in &standings.each {
                let Some((_, stands)) = standing.stands else { continue };
                assert!(!standing.latest.events.is_empty(), "how the key came in");
                for event in standing.latest.events.iter() {
                    let kind = match event.by {
                        By::Start => Stands::Opening,
                        By::Sign(..) => Stands::Local,
                        _ => Stands::Established,
                    };
                    assert_eq!(kind, stands);
                    assert_eq!(event.key.tonic, traced.record.target.reading.key.tonic);
                    assert!(event.at <= standings.slice);
                    told += 1;
                }
            }
        }
    });
    assert!(told > 0);
}

/// Whether some interpretation held at the report point gives the moment the reading.
fn is_followed(record: &Record) -> bool {
    record.onward.last().is_some_and(|last| last.states > 0)
}

#[test]
fn a_reading_still_followed_at_the_report_point_is_not_told_as_ruled_out_or_never_begun() {
    let mut followed = 0;
    for_each_trace(|traced, music| {
        let summary = lines(traced, music, false).into_iter().find(|line| line.starts_with("- Summary: "));
        let Some(summary) = summary.filter(|_| is_followed(&traced.record)) else { return };
        assert!(summary.starts_with("- Summary: heard so until"), "{summary}");
        followed += 1;
    });
    assert!(followed > 0);
}

#[test]
fn a_reading_is_told_as_ruled_out_before_the_moment_only_where_it_was() {
    for_each_trace(|traced, music| {
        let Some(line) =
            lines(traced, music, false).into_iter().find(|line| line.contains(", before the moment, "))
        else {
            return;
        };
        let moment = music.place(traced.record.target.at);
        assert!(!line.contains(&format!("ruled out at {moment}, before")), "{line}");
    });
}

/// How the trace tells an applied chord that brings in F minor beside C major, heard at the start of the cadence fixture,
/// whose first slice has the notes of a C major triad.
#[test]
fn a_sign_in_a_chord_that_does_not_sound_in_full_says_which_of_its_notes_do() {
    let (score, search) = searched(FIXTURES[0]);
    let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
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
fn a_figure_that_goes_for_two_chords_is_traced_as_both() {
    let (_, search) = searched(FIXTURES[0]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let qualities: Vec<Quality> =
        labels_bearing("i7 in a", default, (&search, &[])).iter().map(|l| l.quality).collect();
    assert_eq!(qualities, [Quality::MinorSeventh, Quality::MinorMajorSeventh]);
}

#[test]
fn a_reading_that_the_offering_weighed_bears_its_name_where_the_vocabulary_writes_another_chord_so() {
    let (_, search) = searched(FIXTURES[0]);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let of_third = Chord { root: 0, quality: Quality::DominantSeventh };
    let weighed = Label::new(Key::new(2, Mode::Minor), None, of_third, 0);
    let bearing = labels_bearing(&format!("{} in d", weighed.figure()), default, (&search, &[weighed]));
    assert!(bearing.contains(&weighed) && bearing.len() == 2, "{bearing:?}");
}
