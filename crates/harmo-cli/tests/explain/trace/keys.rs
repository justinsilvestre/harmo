//! That what a trace says of the music is so: each chord it tells is compared with the notes at the places it names, and each
//! refusal with what the interpretations held.

use super::{FIXTURES, cases, listener_args, searched};
use harmo::engine::search::listener::trace::{Came, KeyEvent, KeyHeard, Record, Stands};
use harmo::pitch::Tpc;
use harmo::rules::key::in_play::Sign;
use harmo::theory::chord::{Chord, QUALITIES, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_cli::explain::trace::keys::brings_in;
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

/// The first chord named in a text, with the text after its name.
fn chord_named(text: &str) -> Option<(Chord, &str)> {
    let chords =
        (-15..=20).flat_map(|root| QUALITIES.into_iter().map(move |quality| Chord { root, quality }));
    let named = chords.map(|chord| (chord, format!("{} from ", words::chord(chord))));
    let found = named.filter_map(|(chord, name)| text.find(&name).map(|at| (at, chord, at + name.len())));
    found.min_by_key(|(at, ..)| *at).map(|(_, chord, end)| (chord, &text[end..]))
}

#[test]
fn each_chord_told_from_a_place_has_the_notes_there_that_the_trace_says() {
    let mut told = 0;
    for_each_trace(|traced, music| {
        let places: Vec<String> = (0..music.slices.len()).map(|slice| music.place(slice)).collect();
        for line in lines(traced, music, true) {
            let mut rest = line.as_str();
            while let Some((chord, after)) = chord_named(rest) {
                rest = after;
                let at_place = (places.iter().enumerate()).filter(|(_, place)| after.starts_with(*place));
                let Some((start, place)) = at_place.max_by_key(|(_, place)| place.len()) else {
                    panic!("no such place: {line}");
                };
                // The chord before a tonic is heard up to where the tonic begins, which the text tells just before it.
                let until = (start + 12).min(music.slices.len() - 1);
                let silent: Vec<Tpc> =
                    chord.members().filter(|&tpc| !sounds(music, tpc, (start, until))).collect();
                let says_which = after[place.len()..].starts_with(" (");
                assert!(silent.is_empty() || says_which, "{} silent: {line}", words::chord(chord));
                told += 1;
            }
        }
    });
    assert!(told > 0);
}

#[test]
fn a_key_in_force_is_told_by_an_event_heard_by_the_interpretations_that_hold_it() {
    let mut told = 0;
    for_each_trace(|traced, _| {
        for (named, _) in traced.record.followed.iter().chain(&traced.record.keys) {
            let Some(stands) = named.stands else { continue };
            let came = stands.came.expect("how the key came in");
            let (kind, heard) = match came {
                Came::FromStart => (Stands::Opening, None),
                Came::Signed(heard) => (Stands::Local, Some(heard)),
                Came::AtCadence(heard) => (Stands::AtCadence, Some(heard)),
                Came::Settled(_, _, heard) | Came::Confirmed(_, heard) => (Stands::Established, heard),
                Came::TookOver(_) => (Stands::Established, None),
            };
            assert_eq!(kind, stands.stands);
            if let Some(heard) = heard {
                assert_eq!(heard.key.tonic, traced.record.target.reading.key.tonic);
                assert!(heard.start <= heard.slice && heard.slice <= named.slice);
                told += 1;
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

/// How the trace tells a sign that brings in F minor beside C major in a chord heard at the start of the cadence fixture,
/// whose first slice has the notes of a C major triad.
fn told_of_sign(sign: Sign, chord: Chord) -> String {
    let (score, search) = searched(FIXTURES[0]);
    let music = Music { score: &score, slices: &search.slices, offered: &[], elsewhere: &[] };
    let (key, held) = (Key::new(-1, Mode::Minor), Key::new(0, Mode::Major));
    let event = KeyEvent::Sign(sign);
    brings_in(&KeyHeard { event, key, held, slice: 0, chord, start: 0, before: None, silent: 0 }, music)
}

#[test]
fn a_sign_in_a_chord_that_does_not_sound_in_full_says_which_of_its_notes_do() {
    let seventh = Chord { root: 0, quality: Quality::DominantSeventh };
    let told = told_of_sign(Sign::Applied, seventh);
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
