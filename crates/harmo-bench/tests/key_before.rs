//! The key before a cadence kept in play beside the key it confirmed (`listener_before_until_heard`,
//! docs/design/listener-state.md, decision 7), checked on real places where a section ends with a cadence in the
//! relative minor on a downbeat (`--short-measures 1`) and the music goes back to the key before: with the setting
//! on, alone or kept only after a cadence in the relative or parallel key (`listener_before_only_relative`), the
//! closing tonic of the key before is no longer named in the minor key that cadence confirmed.
//!
//! The setting is read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests key_before`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::meter::ShortMeasures;
use harmo::score::slicing::{Reckoning, Slice, slice_score_with};

/// A moment after a cadence in another key, and a reading of it in that key.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// The reading, as key and figure.
    reading: (&'static str, &'static str),
}

/// Bach's chorale 74, m. 13, beat 1: the final tonic of F after C7. The first phrase closed in D minor on the
/// downbeat of m. 4, before the repeat; the music is back in F by m. 7.
const CHORALE_074: Place =
    Place { piece: "early-choral-bach-johann-sebastian-chorales-074", moment: 45.0, reading: ("d", "III") };

/// Bach's chorale 98, m. 13, beat 1: the final tonic of D after A. The second phrase closed in B minor on the
/// downbeat of m. 4, before the repeat.
const CHORALE_098: Place =
    Place { piece: "early-choral-bach-johann-sebastian-chorales-098", moment: 45.0, reading: ("b", "III") };

const PLACES: &[Place] = &[CHORALE_074, CHORALE_098];

#[test]
fn the_closing_tonic_of_the_key_before_is_not_named_in_the_key_of_an_earlier_section_end_cadence() {
    if !is_evidence_run("key before") {
        return;
    }
    for place in PLACES {
        let slices = slices_of(place.piece);
        let at =
            slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
        let offered = |kept: bool, relative: bool| {
            let (rules, mut config) = listener_states_setup();
            set_setting(&mut config, "listener_before_until_heard", if kept { 1.0 } else { 0.0 });
            set_setting(&mut config, "listener_before_only_relative", if relative { 1.0 } else { 0.0 });
            let analysis = analyze(&slices, &rules, &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|l| l.key.name() == place.reading.0 && l.figure() == place.reading.1)
        };
        let found = (offered(false, false), offered(true, false), offered(true, true));
        assert_eq!(found, (true, false, false), "{} at {}", place.piece, place.moment);
    }
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    let reckoning = Reckoning { short_measures: ShortMeasures::Paired, grid_times: true };
    slice_score_with(&read_piece(&manifest, id), reckoning)
}
