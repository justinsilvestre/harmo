//! The notes of a chord foreign to the key held count toward a sign only while the chord sounds
//! (`listener_sign_within_chord`), and not as a chromatic passing or neighbor tone that no other member of the chord
//! sounds beside (`listener_sign_chromatic_tone`; docs/design/listener-state.md, decision 44), checked on real
//! places where an applied chord's only foreign member is first struck after the next harmony has begun, or only as
//! such a tone.
//!
//! The setting is read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests sign_within_chord`.

use crate::common::{alternatives_lock, corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::engine::search::listener::alternative::{self, Alternative};
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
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
    /// The setting tried.
    setting: Alternative,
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
        setting: Alternative::SignWithinChord,
        sound: (true, false),
    },
    // Bach, chorale 107, m. 17, beat 2: D–F–A♭–C, read as viiø⁷/V in A♭ over C–E♭–G. Its D sounds only in the G major
    // chord after it.
    Place {
        piece: "early-choral-bach-johann-sebastian-chorales-107",
        at: 62.0,
        chord: ("D", Quality::HalfDiminishedSeventh),
        held: ("Ab", "major"),
        setting: Alternative::SignWithinChord,
        sound: (true, false),
    },
    // Beethoven, WoO 73, m. 17, beat 2.5: the melody alone runs A♭–A–B♭–B–C, read as viiø⁷/ii in B♭. Its B♮ is a
    // chromatic passing tone sounding alone.
    Place {
        piece: "variations-and-grounds-beethoven-ludwig-van-woo-73",
        at: 65.5,
        chord: ("B", Quality::HalfDiminishedSeventh),
        held: ("Bb", "major"),
        setting: Alternative::SignChromaticTone,
        sound: (true, false),
    },
    // Bach, chorale 43, m. 16, beat 3: B–D♯–F♯ over A, read as B major seventh in E. Its A♯ sounds only in the bass
    // line A–A♯–B, under G–C♯–E, with no other member beside it.
    Place {
        piece: "early-choral-bach-johann-sebastian-chorales-043",
        at: 63.0,
        chord: ("B", Quality::MajorSeventh),
        held: ("E", "major"),
        setting: Alternative::SignChromaticTone,
        sound: (true, false),
    },
];

#[test]
fn a_foreign_member_heard_only_outside_the_chord_is_no_sign() {
    if !is_evidence_run("sign within chord") {
        return;
    }
    let _lock = alternatives_lock();
    let manifest = corpus_manifest().expect("data/ is present");
    for place in PLACES {
        let slices: Vec<Slice> = slice_score(&read_piece(&manifest, place.piece));
        let at = slices.iter().position(|s| (s.start - place.at).abs() < 1e-6).expect("a slice starts there");
        let chord = Chord::new(tpc_from_name(place.chord.0).unwrap(), place.chord.1);
        let held = Key::parse(place.held.0, place.held.1).unwrap();
        let sounds = |on: bool| {
            alternative::set(if on { place.setting as u64 } else { 0 });
            let sounds = sounds_foreign_members(chord, held, &slices, at);
            alternative::set(0);
            sounds
        };
        assert_eq!((sounds(false), sounds(true)), place.sound, "{} at {}", place.piece, place.at);
    }
}

/// The readings that the late or chromatic sign brought in at WoO 73, mm. 16–17, are no longer offered with the
/// settings on, as the bench judges them, two bars after the moment: the E♭ augmented sixths at m. 17, beat 1, and the C minor readings at m. 17, beat 4, over the F
/// seventh A–E♭–F under C.
#[test]
fn the_keys_the_signs_brought_in_at_woo_73_are_no_longer_offered() {
    if !is_evidence_run("sign within chord, offered") {
        return;
    }
    let _lock = alternatives_lock();
    let manifest = corpus_manifest().expect("data/ is present");
    let slices = slice_score(&read_piece(&manifest, "variations-and-grounds-beethoven-ludwig-van-woo-73"));
    let offered = |settings: &[&str], moment: f64| {
        let (rules, mut config) = listener_states_setup();
        config.offer_lag = 8.0;
        for setting in settings {
            set_setting(&mut config, setting, 1.0);
        }
        let at = slices.iter().position(|s| (s.start - moment).abs() < 1e-6).expect("a slice starts there");
        let analysis = analyze(&slices, &rules, &config.engine);
        let labels = offered_at(&analysis, &slices, at, &config);
        labels.iter().map(|l| format!("{} in {}", l.figure(), l.key.name())).collect::<Vec<_>>()
    };
    let within = ["listener_sign_within_chord"];
    let both = ["listener_sign_within_chord", "listener_sign_chromatic_tone"];
    let sixth = |labels: &[String]| labels.iter().any(|l| l == "Ger7 in Eb");
    assert!(sixth(&offered(&[], 64.0)) && !sixth(&offered(&within, 64.0)));
    let in_c = |labels: &[String]| labels.iter().any(|l| l.ends_with(" in c"));
    assert!(in_c(&offered(&within, 67.0)) && !in_c(&offered(&both, 67.0)));
}
