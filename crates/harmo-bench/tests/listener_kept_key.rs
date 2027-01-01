//! A moment keeps the key in which it was first heard, whatever comes later, where that key had shown itself
//! (`harmo::offers::offered::kept_key`), checked on the real scores. It reads the corpus in `data/` and passes without it.

use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::offers::offered::holders::listing;
use harmo::offers::offered::kept_key::kept_key;
use harmo::score::musicxml::read_score;
use harmo::score::slicing::slice_score;
use harmo::theory::key::{Key, Mode};
use std::path::Path;

const CHORALES: &str = "sources/Chorale-Corpus/Bach,_Johann_Sebastian/Chorales";

const C_MAJOR: Key = Key { tonic: 0, mode: Mode::Major };
const C_MINOR: Key = Key { tonic: 0, mode: Mode::Minor };
const E_FLAT_MAJOR: Key = Key { tonic: -3, mode: Mode::Major };
const G_MAJOR: Key = Key { tonic: 1, mode: Mode::Major };
const E_MINOR: Key = Key { tonic: 4, mode: Mode::Minor };

/// Bach's chorale 139, m. 2: V–I in C major follows at m. 3.
#[test]
fn a_moment_keeps_the_key_whose_dominant_goes_to_its_tonic() {
    let chorale = format!("{CHORALES}/139/short_score.mxl");
    if let Some(moment) = Moment::hear(&chorale, ("2", 4.0)) {
        assert!(moment.is_kept);
        assert_eq!(moment.kept, [C_MAJOR]);
        assert!(!moment.alone.contains(&C_MAJOR));
    }
}

/// Bach's chorale 201, m. 1, beat 2: F minor goes to G⁶ and C minor, and is first heard as iv in C minor. Later music goes on in E♭
/// major, but none of the dominants of E♭ is heard in the stretch it would then be given.
#[test]
fn a_moment_keeps_the_key_whose_dominant_is_heard_where_the_later_key_has_none() {
    let chorale = format!("{CHORALES}/201/short_score.mxl");
    if let Some(moment) = Moment::hear(&chorale, ("1", 2.0)) {
        assert!(moment.is_kept);
        assert_eq!(moment.kept, [C_MINOR]);
        assert_eq!(moment.alone, [E_FLAT_MAJOR]);
    }
}

/// Bach's chorale 130, m. 2: B–E is first heard as V–i in E minor, between chords heard in G major, and later as part of G major.
#[test]
fn a_moment_does_not_keep_a_key_visited_from_the_later_one() {
    let chorale = format!("{CHORALES}/130/short_score.mxl");
    if let Some(moment) = Moment::hear(&chorale, ("2", 3.0)) {
        assert!(!moment.is_kept);
        assert!(!moment.kept.contains(&E_MINOR));
    }
}

/// Beethoven's "Waldstein" sonata, op. 53, i, m. 1: the music opens on C major in root position and goes on to D⁷ and G.
#[test]
fn the_music_opens_on_its_tonic() {
    let sonata = "sources/AugmentedNet/rawdata/functional-harmony-micchi/data/BPS/scores/bps_21_01.mxl";
    if let Some(moment) = Moment::hear(sonata, ("1", 1.0)) {
        assert!(moment.is_kept);
        assert_eq!(moment.kept, [C_MAJOR]);
        assert_eq!(moment.alone, [G_MAJOR]);
    }
}

/// Bach's chorale 132 opens on E–G–B, but the dominant of E minor never goes to its tonic in it, so nothing shows that it opened there.
#[test]
fn an_opening_whose_key_never_shows_itself_is_not_kept() {
    let chorale = format!("{CHORALES}/132/short_score.mxl");
    if let Some(moment) = Moment::hear(&chorale, ("1", 1.0)) {
        assert!(!moment.is_kept);
        assert!(!moment.kept.contains(&E_MINOR));
    }
}

struct Moment {
    is_kept: bool,
    /// The keys of the readings ranked first by all the music heard alone.
    alone: Vec<Key>,
    /// Those of the readings ranked first.
    kept: Vec<Key>,
}

impl Moment {
    /// The moment at `(bar, beat)` of the piece, heard to the end; `None` without the corpus.
    fn hear(piece: &str, (bar, beat): (&str, f64)) -> Option<Moment> {
        let score = read_score(&Path::new("../../data").join(piece)).ok()?;
        let bar_start = |number: &str| score.measures.iter().find(|m| m.number == number).map(|m| m.start);
        let slices = slice_score(&score);
        let start = bar_start(bar).expect("the bar") + beat - 1.0;
        let at = slices.iter().position(|slice| (slice.start - start).abs() < 1e-3).expect("a slice");
        let config = OfferConfig::default();
        let rules = RuleSet::new(harmo::rules::default_rules(), &Overrides::new()).expect("the rules build");
        let analysis = analyze(&slices, &rules, &config.engine);
        let heard = Heard::at(&analysis, &slices, at, f64::INFINITY);
        let keys = |config: &OfferConfig| {
            let listing = listing(&heard, config).expect("readings are offered");
            let mut keys: Vec<Key> = listing.ranked_first().map(|label| label.key).collect();
            keys.dedup();
            keys
        };
        let unkept = OfferConfig { keeps_keys: false, ..config.clone() };
        let is_kept = kept_key(&heard, &config).is_some();
        Some(Moment { is_kept, alone: keys(&unkept), kept: keys(&config) })
    }
}
