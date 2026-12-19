//! The key at the opening with a chromatic tone in it (docs/design/listener-state.md, "The key at the opening"),
//! checked on real places where a note outside the home key's scale, heard after its tonic, ruled the home key out
//! and left a key whose minor scale holds both forms of the note (`listener_alt_opening_chromatic`); where the
//! tonic after an applied dominant then settled the opening on the applied chord's goal
//! (`listener_alt_opening_tonicization`); and where a cadence in a local tonic settled the opening though its
//! dominant's own key held every note (`listener_alt_opening_local_ambiguous`).
//!
//! The settings are read by the rules process-wide, as every trial setting of the listener is, so these tests are
//! run on their own: `HARMO_EVIDENCE_TESTS=1 cargo test --release -p harmo-bench --test tests opening_chromatic`.

use crate::common::{alternatives_lock, corpus_manifest, is_evidence_run, listener_states_setup, read_piece};
use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::offers::offered::holders::offered_at;
use harmo::offers::settings::set_setting;
use harmo::score::slicing::{Slice, slice_score};

/// What is looked for among the readings offered.
#[derive(Clone, Copy)]
enum Sought {
    /// A reading, as key and figure.
    Reading(&'static str, &'static str),
    /// Any reading in the key.
    Key(&'static str),
}

/// A moment at the opening of a piece, with the settings the place was found under, the trial settings turned on,
/// what is looked for, and whether it is offered without and with them.
struct Place {
    piece: &'static str,
    /// The moment, in quarter notes from the start.
    moment: f64,
    /// Settings on in both runs.
    base: &'static [&'static str],
    /// The trial settings turned on.
    trial: &'static [&'static str],
    /// Whether the resolution test (`chord.propose_resolution.holds`) is on in both runs.
    holds: bool,
    sought: Sought,
    /// Whether it is offered without the trial settings and with them.
    offered: (bool, bool),
}

const CHROMATIC: &[&str] = &["listener_alt_opening_chromatic"];
const TONICIZATION: &[&str] = &["listener_alt_opening_chromatic", "listener_alt_opening_tonicization"];

const PLACES: &[Place] = &[
    // Beethoven, op. 18/6/i, m. 4, beat 1: B♭ major from the first bar, whose lower neighbour E♮ in m. 1 ruled
    // B♭ out.
    Place {
        piece: "quartets-beethoven-ludwig-van-op018-no6-1",
        moment: 12.0,
        base: &[],
        trial: CHROMATIC,
        holds: false,
        sought: Sought::Reading("Bb", "I"),
        offered: (false, true),
    },
    // Mozart, K. 280/i, m. 24, beat 3: F major, ruled out at m. 3 by the seventh E♭ of V7/IV, held only by G minor's
    // scale with both its sixths; with the bass after a rest heard as such, F came back only as a local tonic.
    Place {
        piece: "piano-sonatas-mozart-wolfgang-amadeus-k280-1",
        moment: 71.0,
        base: &["listener_bass_after_rest"],
        trial: CHROMATIC,
        holds: false,
        sought: Sought::Reading("F", "ii6"),
        offered: (false, true),
    },
    // Emilie Mayer, op. 7/1, m. 4, beat 1: the A♭ tonic of the first bar, then vii°65/ii (A♮, G♭) going to ii6,
    // which settled the opening on B♭ minor.
    Place {
        piece: "openscore-liedercorpus-mayer-emilie-3-lieder-op-7-1-du-bist-wie-eine-blume",
        moment: 12.0,
        base: &[],
        trial: TONICIZATION,
        holds: false,
        sought: Sought::Key("bb"),
        offered: (true, false),
    },
    // Mozart, K. 576/iii, m. 188, beat 1: the D major tonic of the first bar, then D♯ going to the E minor triad,
    // ii6, which settled the opening on E minor for the movement.
    Place {
        piece: "piano-sonatas-mozart-wolfgang-amadeus-k576-3",
        moment: 374.0,
        base: &[],
        trial: TONICIZATION,
        holds: false,
        sought: Sought::Key("e"),
        offered: (true, false),
    },
    // Bach, chorale 308, m. 6, beat 2: A major, ruled out by the D♯ of V65/V in m. 2; with the resolution test on,
    // C♯7 going to F♯ minor in m. 5 settled the opening on F♯ minor, held through the return to A.
    Place {
        piece: "early-choral-bach-johann-sebastian-chorales-308",
        moment: 22.0,
        base: &[],
        trial: TONICIZATION,
        holds: true,
        sought: Sought::Key("f#"),
        offered: (true, false),
    },
    // Chopin, op. 10/1, m. 38, beat 1: the C major arpeggio of mm. 1-2 going to F in m. 3, heard as a cadence in F as
    // a local tonic of D minor, settled the opening on F.
    Place {
        piece: "keyboard-other-chopin-frederic-etudes-op-10-1",
        moment: 148.0,
        base: &[],
        trial: &["listener_alt_opening_local_ambiguous"],
        holds: false,
        sought: Sought::Key("F"),
        offered: (true, false),
    },
];

#[test]
fn the_home_key_heard_first_stays_through_a_chromatic_tone_and_its_tonicization() {
    if !is_evidence_run("opening chromatic") {
        return;
    }
    let _lock = alternatives_lock();
    for place in PLACES {
        let slices = slices_of(place.piece);
        let at =
            slices.iter().position(|s| (s.start - place.moment).abs() < 1e-6).expect("a slice starts there");
        let offered = |trial: bool| {
            let (_, mut config) = listener_states_setup();
            for name in place.base {
                set_setting(&mut config, name, 1.0);
            }
            for name in place.trial {
                set_setting(&mut config, name, if trial { 1.0 } else { 0.0 });
            }
            let analysis = analyze(&slices, &rules(place.holds), &config.engine);
            let labels = offered_at(&analysis, &slices, at, &config);
            labels.iter().any(|l| match place.sought {
                Sought::Reading(key, figure) => l.key.name() == key && l.figure() == figure,
                Sought::Key(key) => l.key.name() == key,
            })
        };
        assert_eq!((offered(false), offered(true)), place.offered, "{} at {}", place.piece, place.moment);
    }
}

/// The default rules, with the resolution test on where asked.
fn rules(holds: bool) -> RuleSet {
    let overrides: Overrides =
        [("chord.propose_resolution.holds".to_string(), if holds { 1.0 } else { 0.0 })].into_iter().collect();
    RuleSet::new(harmo::rules::default_rules(), &overrides).expect("the rules build")
}

fn slices_of(id: &str) -> Vec<Slice> {
    let manifest = corpus_manifest().expect("data/ is present");
    slice_score(&read_piece(&manifest, id))
}
