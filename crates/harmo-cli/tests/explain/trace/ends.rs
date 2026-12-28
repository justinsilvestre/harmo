//! How a trace tells each kind of end of a reading, on places of the fixtures.

use super::searched;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};
use harmo::theory::label::Label;
use harmo_cli::explain::trace::Trace;

/// Why the reading named is offered or not for slice `at` of a fixture, as its trace sums it up.
fn told(fixture: &str, at: usize, name: &str) -> String {
    let (score, search) = searched(fixture);
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    Trace::of((&score, &search), at, (&[name.to_string()], default)).why_not_offered(false)
}

fn assert_told(told: &str, parts: &[&str]) {
    let mut rest = told;
    for part in parts {
        let at = rest.find(part).unwrap_or_else(|| panic!("no {part:?} in its place in: {told}"));
        rest = &rest[at + part.len()..];
    }
}

#[test]
fn a_reading_offered_is_told_with_its_place_and_why() {
    let told = told("cadence.musicxml", 0, "I in C");
    assert_told(&told, &["It is offered, in place 1:", "bass", "(B&S p. 125)"]);
}

#[test]
fn a_reading_offered_as_another_name_is_told_with_the_reading_it_answers() {
    let told = told("modulation.musicxml", 4, "viio6/V in C");
    assert_told(&told, &["It is offered", "the other name of V43/V in C major"]);
}

#[test]
fn a_reading_left_out_is_told_with_what_left_it_out() {
    let told = told("cadence.musicxml", 0, "VII in d");
    assert_told(
        &told,
        &[
            "go on give the moment this reading, but it is not offered:",
            "in the count that decides what is offered, it has 10.7 points more against it than I in C major",
            "From 9.3 points on, as much as a change of key counts, a reading is not offered.",
            "D minor suits the music just around the moment less well than F major (8.5)",
            "the C major triad is in D minor, but lacks the leading tone and so points to the tonic less than the dominant does (2.2)",
        ],
    );
}

#[test]
fn a_reading_over_another_bass_is_told_with_the_reading_given() {
    let told = told("cadence.musicxml", 0, "ii6 in d");
    assert_told(
        &told,
        &["go on hear its chord in D minor here, but over another bass: ii in D minor, over E."],
    );
}

#[test]
fn a_reading_that_ends_at_the_moment_is_told_with_the_chord_and_its_notes_that_sound() {
    let told = told("cadence.musicxml", 0, "V+ in F");
    let chord = "the C augmented triad heard at m. 1, beat 1 (of its notes only C and E sound there)";
    assert_told(&told, &["ends at the moment itself:", chord, "is ruled out", "G♯", "(KPA pp. 82, 121)"]);
}

#[test]
fn a_reading_that_ends_later_is_told_with_the_place_and_the_chord_that_followed() {
    let told = told("cadence.musicxml", 0, "iii6 in F");
    assert_told(
        &told,
        &["end at m. 3, beat 1:", "by then they had gone on to the B♭ major triad", "is ruled out"],
    );
}

#[test]
fn a_chord_that_the_notes_do_not_suggest_is_told_so() {
    let told = told("cadence.musicxml", 0, "ii6 in C");
    assert_told(&told, &["do not suggest the D minor triad:", "none of its notes sounds"]);
}

#[test]
fn a_chord_that_the_key_has_no_name_for_is_told_so() {
    let (score, search) = searched("cadence.musicxml");
    let reading = Label::new(Key::new(6, Mode::Major), None, Chord::new(0, Quality::Major), 0);
    let told = Trace::of((&score, &search), 0, (&[], reading)).why_not_offered(false);
    assert_told(&told, &["the notes suggest the C major triad", "F♯ major has no such chord"]);
}

#[test]
fn a_key_that_the_music_cannot_enter_is_told_with_the_keys_held() {
    let told = told("modulation.musicxml", 2, "bIII43 in E");
    assert_told(
        &told,
        &[
            "the music cannot enter E major with it from",
            "its G♮ and D♮ lie outside E major's scale",
            "(KPA pp. 302–304)",
        ],
    );
}

#[test]
fn a_first_chord_outside_the_key_is_told_with_the_note_outside_it() {
    let told = told("cadence.musicxml", 0, "viiø65/iii in Gb");
    assert_told(&told, &["in G♭ major it does not begin, as C♮", "lies outside G♭ major"]);
}

#[test]
fn a_key_that_no_sign_brings_in_is_told_with_the_signs_that_are_missing() {
    let told = told("modulation.musicxml", 9, "v6 in d");
    assert_told(
        &told,
        &["They hear it as ii6 in G major", "no sign points to D minor from C major or G major", "tonic"],
    );
}

#[test]
fn a_reading_that_ended_before_the_moment_is_told_with_where() {
    let told = told("modulation.musicxml", 2, "ii6 in G");
    assert_told(
        &told,
        &[
            "heard this chord in this key before, but the last of them end at m. 1, beat 3:",
            "F, A and C",
            "state the F major triad",
        ],
    );
}

#[test]
fn a_sign_of_a_key_is_told_with_its_notes() {
    let (score, search) = searched("modulation.musicxml");
    let default = search.analysis.layers.segment(search.analysis.settled[0]).label();
    let names = ["viio in G", "I64 in G", "ii in G"].map(String::from);
    let told = Trace::of((&score, &search), 5, (&names, default)).lines.join("\n");
    let parts = [
        "belongs to G major rather than to C major. F♯ at m. 3, beat 3 lies outside C major",
        "tonic six-four, going to its dominant: over its bass, D, comes F♯ at m. 3, beat 3",
        "common to G major and C major, and F♯, which only G major has, sounds at m. 3, beat 3",
    ];
    assert_told(&told, &parts);
}
