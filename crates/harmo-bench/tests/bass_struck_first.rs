//! The bass of the moment's beat taken as the bass struck first in it (`listener_bass_struck_first`,
//! docs/design/listener-state.md, decision 25), checked on real places where a half-note beat holds a bass
//! arpeggiation, or a bass and a pickup above it, once the measure split at a repeat begins on its downbeat
//! (`--short-measures 1`), and one more where the bass is struck under a higher line: with the setting on,
//! the reading over the bass struck on the beat is offered, and the one over a later, higher note is not.
//!
//! The setting is read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests bass_struck_first`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::meter::ShortMeasures;
use harmo::score::slicing::{Reckoning, Slice, slice_score_with};

/// A moment in a beat whose bass is struck first and then left, a reading of it, and whether the reading is offered
/// with the setting on.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// The reading, as key and figure.
    reading: (&'static str, &'static str),
    offered: bool,
}

const PLACES: &[Place] = &[
    // Mozart's K. 25, m. 18, beat 2: the tonic after the theme's cadence, the bass D4, then A3 and D3, one quarter
    // each, under D5. The beat begins with D4 struck.
    Place {
        piece: "variations-and-grounds-mozart-wolfgang-amadeus-k025",
        moment: 70.0,
        reading: ("D", "I"),
        offered: true,
    },
    // Haydn's op. 20 no. 4/ii, m. 18: the arrival of a cadence in D minor, bare D octaves, then A2 and D2.
    Place {
        piece: "quartets-haydn-franz-joseph-op20-no4-2",
        moment: 35.0,
        reading: ("d", "i"),
        offered: true,
    },
    // Mozart's K. 25, m. 72, beat 3: D3 at the end of a bass scale under the tonic, then the pickup A4. Over A, the
    // pickup, the chord would be iii65.
    Place {
        piece: "variations-and-grounds-mozart-wolfgang-amadeus-k025",
        moment: 287.0,
        reading: ("D", "iii65"),
        offered: false,
    },
    // Haydn's op. 20 no. 2/iv, m. 13: E3 struck under C5, then A4 and A3, the A minor chord over E. Over A3, a later,
    // higher note, the chord would be IV6, F not sounding.
    Place {
        piece: "quartets-haydn-franz-joseph-op20-no2-4",
        moment: 36.0,
        reading: ("C", "IV6"),
        offered: false,
    },
];

#[test]
fn the_bass_struck_first_in_the_beat_is_the_bass_heard() {
    if !is_evidence_run("bass struck first") {
        return;
    }
    for place in PLACES {
        let slices = slices_of(place.piece);
        let at =
            slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
        let offered = |first: bool| {
            let (rules, mut config) = listener_states_setup();
            set_setting(&mut config, "listener_bass_struck_first", if first { 1.0 } else { 0.0 });
            let analysis = analyze(&slices, &rules, &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|l| l.key.name() == place.reading.0 && l.figure() == place.reading.1)
        };
        let expected = (!place.offered, place.offered);
        assert_eq!((offered(false), offered(true)), expected, "{} at {}", place.piece, place.moment);
    }
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    let reckoning = Reckoning { short_measures: ShortMeasures::Paired, grid_times: true };
    slice_score_with(&read_piece(&manifest, id), reckoning)
}
