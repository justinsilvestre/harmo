//! The test of the chords a beat's resolutions propose (`chord.propose_resolution.holds`, docs/design/listener-state.md,
//! "Notes outside the chord"), checked on real places: with the test on, a chord that lacks a note the upper voices
//! move to is not proposed on the beat, and the reading it brought in is no longer offered.
//!
//! They run only with `HARMO_EVIDENCE_TESTS` set, as the other tests on real pieces do.

use crate::common::{corpus_manifest, is_evidence_run, listener_setup, read_piece};
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::pitch::tpc_from_name;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};

/// A place where a chord came in on a beat from the notes its voices move to, though it lacks some of them.
struct Place {
    piece: &'static str,
    /// The beat, in quarter notes from the start.
    beat: f64,
    /// The chord proposed there, by its root and quality.
    chord: (&'static str, Quality),
    /// The moment, in quarter notes, and the reading that chord led to there, as key and figure.
    offered: (f64, &'static str, &'static str),
}

/// Bach's chorale 343, m. 11, beat 2: B–D♯–F♯ over B moves to A, C♯ and E, and E minor, of which only B sounds,
/// came in there; G, brought in by the applied chord before it, then stayed in play to m. 12, where vi in G was
/// offered.
const CHORALE_343: Place = Place {
    piece: "early-choral-bach-johann-sebastian-chorales-343",
    beat: 31.0,
    chord: ("E", Quality::Minor),
    offered: (33.0, "G", "vi"),
};

/// Bach's chorale 081, m. 8, beat 2: D and F over G♯ move to C♯ and E, and E major, which lacks the C♯, came in
/// there; at m. 8, beat 3 it was offered as V6/iii in F.
const CHORALE_081: Place = Place {
    piece: "early-choral-bach-johann-sebastian-chorales-081",
    beat: 29.0,
    chord: ("E", Quality::Major),
    offered: (30.0, "F", "V6/iii"),
};

/// The places checked.
const PLACES: &[Place] = &[CHORALE_343, CHORALE_081];

#[test]
fn a_chord_that_lacks_a_note_the_voices_move_to_is_not_proposed_on_the_beat() {
    if !is_evidence_run("held resolutions") {
        return;
    }
    for place in PLACES {
        let slices = slices_of(place.piece);
        let at = slice_at(&slices, place.beat);
        let chord = Chord::new(tpc_from_name(place.chord.0).unwrap(), place.chord.1);
        let proposed =
            |holds: f32| rules(holds).chord.propose(&slices, at).iter().any(|(offered, _)| *offered == chord);
        assert_eq!((proposed(0.0), proposed(1.0)), (true, false), "{} at {}", place.piece, place.beat);
    }
}

#[test]
fn the_reading_that_chord_led_to_is_no_longer_offered() {
    if !is_evidence_run("held resolutions") {
        return;
    }
    for place in PLACES {
        let slices = slices_of(place.piece);
        let (moment, key, figure) = place.offered;
        let at = slice_at(&slices, moment);
        let offered = |holds: f32| {
            let (_, config) = listener_setup();
            let analysis = analyze(&slices, &rules(holds), &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|label| label.key.name() == key && label.figure() == figure)
        };
        assert_eq!((offered(0.0), offered(1.0)), (true, false), "{} at {moment}", place.piece);
    }
}

fn rules(holds: f32) -> RuleSet {
    let overrides: Overrides = [("chord.propose_resolution.holds".to_string(), holds)].into_iter().collect();
    RuleSet::new(harmo::rules::default_rules(), &overrides).expect("the rules build")
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    slice_score(&read_piece(&manifest, id))
}

fn slice_at(slices: &[Slice], start: f64) -> usize {
    slices.iter().position(|slice| (slice.start - start).abs() < 1e-6).expect("a slice starts there")
}
