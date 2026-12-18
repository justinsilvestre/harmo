//! The tonic over its bass at a cadence whose upper notes hold the dominant's (`listener_tonic_arrival`), borne out
//! by its bass after its dominant (`listener_tonic_settled`), and the readings held where the notes bear out none in
//! full (`listener_offer_by_root`; docs/design/listener-state.md, decision 24), checked on real places where the bass leaves a dominant's root for the tonic under the dominant's
//! notes held over, with the dominant ruled out there (`listener_tonic_bass`, `listener_tonic_bass_entry`).
//!
//! The settings are read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests offer_by_root`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::pitch::pitch_class;
use harmo::score::slicing::slice_score;
use harmo::theory::label::Label;

/// A moment where the bass reaches the tonic from its dominant under the dominant's upper notes.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// The pitch class of the bass, the tonic.
    bass: u8,
}

/// Beethoven's op. 18 no. 4/iv, m. 24, beat 1: A♭2 under D♭4, G4 and B♭4 after E♭7, resolving to C and A♭ at beat 3;
/// I in A♭ (KPA p. 198).
const OP_18_4: Place = Place { piece: "quartets-beethoven-ludwig-van-op018-no4-4", moment: 93.0, bass: 8 };

/// Mozart's K. 398, m. 174, beat 1: F1 and F2 under E3, G3 and B♭3 after C and B♭ over C, resolving to F and A at
/// m. 175; I in F.
const K_398: Place =
    Place { piece: "variations-and-grounds-mozart-wolfgang-amadeus-k398", moment: 540.0, bass: 5 };

/// Haydn's op. 20 no. 4/ii, m. 54, beat 1: D3 under C♯4, E4 and G4 after A7, resolving to D and F at beat 2.
const OP_20_4: Place = Place { piece: "quartets-haydn-franz-joseph-op20-no4-2", moment: 106.5, bass: 2 };

/// Monteverdi's madrigal book 3, no. 15, m. 9, beat 1: F3, C4, C5 and F5 after the C major triad, a bare fifth; I in F.
const MADRIGAL_3_15: Place =
    Place { piece: "early-choral-monteverdi-claudio-madrigals-book-3-15", moment: 32.0, bass: 5 };

/// One test, since the settings are seen by every search its process runs.
#[test]
fn the_tonic_is_heard_over_its_bass_and_the_readings_over_the_bass_heard_are_held() {
    if !is_evidence_run("tonic arrival and offer by root") {
        return;
    }
    for (place, tonic) in [(&OP_18_4, ("Ab", "I")), (&K_398, ("F", "I"))] {
        let has_tonic =
            |labels: &[Label]| labels.iter().any(|l| l.key.name() == tonic.0 && l.figure() == tonic.1);
        let offered = |on: bool| offered(place, &[("listener_tonic_arrival", on)]);
        let found = (has_tonic(&offered(false)), has_tonic(&offered(true)));
        assert_eq!(found, (false, true), "tonic arrival: {} at {}", place.piece, place.moment);
    }
    {
        let place = &MADRIGAL_3_15;
        let on_root = |labels: &[Label]| {
            let is_tonic = |l: &Label| l.tonicized.is_none() && l.degree.number == 1 && l.inversion == 0;
            labels.iter().all(|l| is_tonic(l) && pitch_class(l.root) == place.bass)
        };
        let has_tonic = |labels: &[Label]| labels.iter().any(|l| l.key.name() == "F" && l.figure() == "I");
        let settings = |on: bool| {
            [
                ("listener_tonic_arrival", true),
                ("listener_offer_by_root", true),
                ("listener_tonic_settled", on),
            ]
        };
        let (without, with) = (offered(place, &settings(false)), offered(place, &settings(true)));
        assert!(
            has_tonic(&with) && on_root(&with) && !on_root(&without),
            "tonic settled: {} at {}: {with:?} readings offered without it: {}",
            place.piece,
            place.moment,
            without.len()
        );
    }
    for place in [&OP_18_4, &K_398, &OP_20_4] {
        let over_bass = |labels: &[Label]| labels.iter().all(|l| pitch_class(l.bass()) == place.bass);
        let offered = |on: bool| offered(place, &[("listener_offer_by_root", on)]);
        let (without, with) = (offered(false), offered(true));
        assert!(
            !with.is_empty() && over_bass(&with) && !over_bass(&without),
            "offer by root: {} at {}: {with:?}",
            place.piece,
            place.moment
        );
    }
}

/// The readings offered once settled at the place, by the listener states with the dominant ruled out over the
/// tonic bass, and the settings given.
fn offered(place: &Place, settings: &[(&str, bool)]) -> Vec<Label> {
    let manifest = corpus_manifest().expect("data/ is present");
    let score = read_piece(&manifest, place.piece);
    let slices = slice_score(&score.heard_until(place.moment + 8.0));
    let at = slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
    let (_, mut config) = listener_states_setup();
    for name in ["listener_tonic_bass", "listener_tonic_bass_entry"] {
        set_setting(&mut config, name, 1.0);
    }
    for &(name, on) in settings {
        set_setting(&mut config, name, if on { 1.0 } else { 0.0 });
    }
    let rules = RuleSet::new(harmo::rules::default_rules(), &Weights::new()).expect("the rules build");
    let analysis = analyze(&slices, &rules, &config.engine);
    offered_at(&analysis, &slices, at, &config.settled())
}
