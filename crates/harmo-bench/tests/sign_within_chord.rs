//! The notes of a chord foreign to the key held count toward a sign only while the chord sounds
//! (`listener_sign_within_chord`, docs/design/listener-state.md, decision 44), checked on real places where an
//! applied chord's only foreign member is first struck after the next harmony has begun.
//!
//! The setting is read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests sign_within_chord`.

use crate::common::{corpus_manifest, is_evidence_run, read_piece};
use harmo::engine::search::listener::alternative::{self, Alternative};
use harmo::pitch::tpc_from_name;
use harmo::rules::key::sign::sounds_foreign_members;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;

/// A chord heard in a key held, at a slice where its notes foreign to that key are sought.
struct Place {
    piece: &'static str,
    /// The slice, in quarter notes from the start.
    at: f64,
    /// The chord's root and quality.
    chord: (&'static str, Quality),
    /// The key held, as tonic and mode.
    held: (&'static str, &'static str),
    /// Whether the foreign members sound with the setting off, and on.
    sound: (bool, bool),
}

const PLACES: &[Place] = &[
    // Beethoven, WoO 73, m. 16, beat 4.5: B♭–D–F struck again, read as V⁷/IV in B♭. Its A♭ first sounds in the
    // melody at 17.2, after A–E♭–F has been struck under F♯ at 17.1.
    Place {
        piece: "variations-and-grounds-beethoven-ludwig-van-woo-73",
        at: 63.5,
        chord: ("Bb", Quality::DominantSeventh),
        held: ("Bb", "major"),
        sound: (true, false),
    },
    // Bach, chorale 107, m. 17, beat 2: D–F–A♭–C, read as viiø⁷/V in A♭ over C–E♭–G. Its D sounds only in the G major
    // chord after it.
    Place {
        piece: "early-choral-bach-johann-sebastian-chorales-107",
        at: 62.0,
        chord: ("D", Quality::HalfDiminishedSeventh),
        held: ("Ab", "major"),
        sound: (true, false),
    },
];

#[test]
fn a_foreign_member_first_struck_under_the_next_harmony_is_no_sign() {
    if !is_evidence_run("sign within chord") {
        return;
    }
    let manifest = corpus_manifest().expect("data/ is present");
    for place in PLACES {
        let slices: Vec<Slice> = slice_score(&read_piece(&manifest, place.piece));
        let at = slices.iter().position(|s| (s.start - place.at).abs() < 1e-6).expect("a slice starts there");
        let chord = Chord::new(tpc_from_name(place.chord.0).unwrap(), place.chord.1);
        let held = Key::parse(place.held.0, place.held.1).unwrap();
        let sounds = |on: bool| {
            alternative::set(if on { Alternative::SignWithinChord as u64 } else { 0 });
            let sounds = sounds_foreign_members(chord, held, &slices, at);
            alternative::set(0);
            sounds
        };
        assert_eq!((sounds(false), sounds(true)), place.sound, "{} at {}", place.piece, place.at);
    }
}
