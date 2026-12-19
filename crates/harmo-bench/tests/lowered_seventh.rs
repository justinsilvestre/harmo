//! The sign of the subdominant key at a chord a major key has only as borrowed by way of its lowered seventh
//! (`listener_alt_lowered_seventh`, docs/design/listener-state.md, decision 43), checked on real places where the
//! resolution test (`chord.propose_resolution.holds`) took away the wrongly begun chord that had brought the
//! subdominant key in: with the sign on, the reading the experts give in that key is offered again.
//!
//! The setting is read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests lowered_seventh`.

use crate::common::{alternatives_lock, corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::slicing::{Slice, slice_score};

/// A moment whose reading in the subdominant key of the key held came in only through a wrongly begun chord.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// The reading, as key and figure.
    reading: (&'static str, &'static str),
}

/// Bach's chorale 148, m. 2, beat 1: F major after a cadence in G, then G and C; ♭VII in G, IV in C. The C major
/// key had come in only through a B half-diminished seventh begun over F–A by the old resolution test.
const CHORALE_148: Place =
    Place { piece: "early-choral-bach-johann-sebastian-chorales-148", moment: 5.0, reading: ("C", "IV") };

/// Monteverdi's madrigal book 3, no. 6, m. 29, beat 1: the F chord after E♭ in a passage in F, V in B♭. B♭ had come
/// in only through an F seventh begun two beats early over E♭.
const MADRIGAL_3_6: Place = Place {
    piece: "early-choral-monteverdi-claudio-madrigals-book-3-06",
    moment: 112.0,
    reading: ("Bb", "V"),
};

const PLACES: &[Place] = &[CHORALE_148, MADRIGAL_3_6];

#[test]
fn the_subdominant_key_reading_lost_with_the_wrongly_begun_chord_is_offered_again_at_its_own_sign() {
    if !is_evidence_run("lowered seventh") {
        return;
    }
    let _lock = alternatives_lock();
    for place in PLACES {
        let slices = slices_of(place.piece);
        let at =
            slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
        let offered = |sign: bool| {
            let (_, mut config) = listener_states_setup();
            set_setting(&mut config, "listener_alt_lowered_seventh", if sign { 1.0 } else { 0.0 });
            let analysis = analyze(&slices, &resolution_rules(), &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|l| l.key.name() == place.reading.0 && l.figure() == place.reading.1)
        };
        assert_eq!((offered(false), offered(true)), (false, true), "{} at {}", place.piece, place.moment);
    }
}

/// The default rules with the resolution test on.
fn resolution_rules() -> RuleSet {
    let overrides: Overrides = [("chord.propose_resolution.holds".to_string(), 1.0)].into_iter().collect();
    RuleSet::new(harmo::rules::default_rules(), &overrides).expect("the rules build")
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    slice_score(&read_piece(&manifest, id))
}
