//! What keeps a local key in play (docs/design/listener-state.md, decisions 17 and 18), checked on real places:
//! with `listener_local_cadence`, a local tonic heard as its tonic triad stays in play where a pre-dominant of it
//! follows, so that the pre-dominant is named in it; with `listener_local_within`, a sign of a key whose tonic triad
//! is diatonic in the local tonic leaves the local tonic in play, so that the chord tonicized is named as its degree.
//! At each place the reading the experts give is offered with the setting on and not with it off.
//!
//! The settings are read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests local_keys`.

use crate::common::{corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::slicing::{Reckoning, Slice, slice_score_with};

/// A moment whose reading the experts give is named in a local key that the listener held just before.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// The reading, as key and figure.
    reading: (&'static str, &'static str),
    /// Whether the kept settings whose key losses these places are, `grid_times` and `listener_bass_after_rest`,
    /// are on in both runs.
    grid_and_rest: bool,
}

/// Beethoven's op. 31/2/i, m. 185, beat 3: the Neapolitan sixth E♭–G–B♭ over G, six beats long, after the D minor
/// chord that its dominant brought in.
const OP31_2_I_185: Place = Place {
    piece: "piano-sonatas-beethoven-ludwig-van-op031-no2-1",
    moment: 738.0,
    reading: ("d", "bII6"),
    grid_and_rest: true,
};

/// Mozart's K. 533/iii, m. 101, beat 1.5: B♭–D♭–F over D♭ after the A♭ chord that its dominant brought in, then the
/// cadential six-four, V7 and I in A♭.
const K533_III_101: Place = Place {
    piece: "piano-sonatas-mozart-wolfgang-amadeus-k533-3",
    moment: 400.5,
    reading: ("Ab", "ii6"),
    grid_and_rest: true,
};

/// Mozart's K. 457/i, m. 56, beat 2: the F minor triad in first inversion in a passage in E♭, the relative major
/// of the key held, after the applied chords of its second and fourth degrees (KPA p. 393).
const K457_I_56: Place = Place {
    piece: "piano-sonatas-mozart-wolfgang-amadeus-k457-1",
    moment: 221.0,
    reading: ("Eb", "ii6"),
    grid_and_rest: false,
};

#[test]
fn the_pre_dominant_after_a_local_tonic_is_named_in_it() {
    check("local cadence", "listener_local_cadence", &[OP31_2_I_185, K533_III_101]);
}

#[test]
fn a_chord_tonicized_within_a_local_key_is_named_as_its_degree() {
    check("local within", "listener_local_within", &[K457_I_56]);
}

fn check(test: &str, setting: &str, places: &[Place]) {
    if !is_evidence_run(test) {
        return;
    }
    for place in places {
        let slices = slices_of(place.piece, place.grid_and_rest);
        let at =
            slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
        let offered = |on: bool| {
            let (rules, mut config) = listener_states_setup();
            if place.grid_and_rest {
                set_setting(&mut config, "listener_bass_after_rest", 1.0);
            }
            set_setting(&mut config, setting, if on { 1.0 } else { 0.0 });
            let analysis = analyze(&slices, &rules, &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|l| l.key.name() == place.reading.0 && l.figure() == place.reading.1)
        };
        assert_eq!((offered(false), offered(true)), (false, true), "{} at {}", place.piece, place.moment);
    }
}

fn slices_of(id: &str, grid_times: bool) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    slice_score_with(&read_piece(&manifest, id), Reckoning { grid_times, ..Reckoning::default() })
}
