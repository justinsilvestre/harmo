//! A major key held heard in its minor mode where that mode has taken over (`listener_alt_minor_passage`,
//! docs/design/listener-state.md, decision 44), checked on real places with the resolution test
//! (`chord.propose_resolution.holds`) and the sign of the subdominant key at the lowered seventh
//! (`listener_alt_lowered_seventh`, decision 43) on: where the music stays in the major key, the subdominant key the
//! sign brings in is still offered; in a passage in the minor mode, the chord on the lowered seventh is the minor
//! key's own and brings the subdominant key in no more.
//!
//! The settings are read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests minor_passage`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::ruleset::{RuleSet, Weights};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::slicing::{Slice, slice_score};

/// A moment, in quarter notes from the start, of a piece, and the key of the readings asked about.
struct Place {
    piece: &'static str,
    moment: f64,
    key: &'static str,
}

/// Bach's chorale 148, m. 2, beat 1: F major after a cadence in G, then G and C, B♮ last heard as G's third.
const CHORALE_148: Place =
    Place { piece: "early-choral-bach-johann-sebastian-chorales-148", moment: 5.0, key: "C" };

/// Monteverdi's madrigal book 3, no. 6, m. 29, beat 1: the F chord after E♭ in a passage in F, A♮ last heard.
const MADRIGAL_3_6: Place =
    Place { piece: "early-choral-monteverdi-claudio-madrigals-book-3-06", moment: 112.0, key: "Bb" };

/// Bach's chorale 236, m. 3, beat 3: G–B–D in a passage in E minor (G♮ throughout, V–i at m. 2), heard where E major
/// is the key held: ♭VII of E is III of E minor, not IV of A.
const CHORALE_236: Place =
    Place { piece: "early-choral-bach-johann-sebastian-chorales-236", moment: 11.0, key: "A" };

/// Schubert's "Im Dorfe" (Winterreise 17), m. 24, beat 1: E–G♯–B over D after a passage in G, heard where A major
/// is the key held. C♮, A's minor third, has sounded since its major third, so the G chords before are no ♭VII of A
/// pointing to D.
const IM_DORFE: Place = Place {
    piece: "openscore-liedercorpus-schubert-franz-winterreise-d-911-17-im-dorfe",
    moment: 138.0,
    key: "D",
};

#[test]
fn the_subdominant_key_is_still_brought_in_where_the_major_mode_goes_on() {
    if !is_evidence_run("minor passage") {
        return;
    }
    for place in [CHORALE_148, MADRIGAL_3_6] {
        assert_eq!(
            offers_key(&place, false),
            offers_key(&place, true),
            "{} at {}",
            place.piece,
            place.moment
        );
        assert!(offers_key(&place, true), "{} at {}", place.piece, place.moment);
    }
}

#[test]
fn the_lowered_seventh_brings_no_subdominant_key_in_a_passage_in_the_minor_mode() {
    if !is_evidence_run("minor passage") {
        return;
    }
    for place in [CHORALE_236, IM_DORFE] {
        let both = (offers_key(&place, false), offers_key(&place, true));
        assert_eq!(both, (true, false), "{} at {}", place.piece, place.moment);
    }
}

/// Reports whether a reading in the place's key is offered at its moment, with the resolution test and the sign of
/// the lowered seventh on, and the minor passage heard where `minor`.
fn offers_key(place: &Place, minor: bool) -> bool {
    let slices = slices_of(place.piece);
    let at = slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
    let (_, mut config) = listener_states_setup();
    set_setting(&mut config, "listener_alt_lowered_seventh", 1.0);
    set_setting(&mut config, "listener_alt_minor_passage", if minor { 1.0 } else { 0.0 });
    let analysis = analyze(&slices, &resolution_rules(), &config.engine);
    let labels = offered_at(&analysis, &slices, at, &config);
    labels.iter().any(|l| l.key.name() == place.key)
}

/// The default rules with the resolution test on.
fn resolution_rules() -> RuleSet {
    let weights: Weights = [("chord.propose_resolution.holds".to_string(), 1.0)].into_iter().collect();
    RuleSet::new(harmo::rules::default_rules(), &weights).expect("the rules build")
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    slice_score(&read_piece(&manifest, id))
}
