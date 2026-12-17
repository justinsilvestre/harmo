//! The properties of step 3 of the texture's build order (docs/design/listener-state.md, "Build order"): a chord's
//! entry, the members heard and the harmony a line implies read the notes the texture analysis finds
//! (`texture_entry`): the dominant sevenths over pedals that the trial of chord skips lost are still held. Each is
//! checked on the real score by the search that holds a listener state. They read the corpus in `data/` and pass
//! without it.

use crate::common::{corpus_manifest, listener_states_setup, read_piece};
use harmo::engine::search::{Analysis, analyze};
use harmo::offers::config::OfferConfig;
use harmo::pitch::tpc_from_name;
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};

const K_265: &str = "variations-and-grounds-mozart-wolfgang-amadeus-k265";
const SPIELMANN: &str =
    "openscore-liedercorpus-reichardt-louise-zwolf-gesange-op-3-09-hier-liegt-ein-spielmann-begraben";
const OP_20_1_2: &str = "quartets-haydn-franz-joseph-op20-no1-2";

#[test]
fn g7_over_the_pedal_g_of_k_265_m302_is_still_held() {
    let lost =
        checked_on(K_265, "303", |piece, analysis, _| piece.lost(analysis, chord("G", DOMINANT), "302"));
    assert_eq!(lost, Some(Vec::new()));
}

#[test]
fn a7_over_d_in_hier_liegt_ein_spielmann_begraben_is_still_held() {
    let lost = checked_on(SPIELMANN, "", |piece, analysis, _| piece.lost(analysis, chord("A", DOMINANT), ""));
    assert_eq!(lost, Some(Vec::new()));
}

#[test]
fn b_flat_7_over_f_in_op_20_no_1_ii_m2_is_still_held() {
    let lost =
        checked_on(OP_20_1_2, "3", |piece, analysis, _| piece.lost(analysis, chord("Bb", DOMINANT), "2"));
    assert_eq!(lost, Some(Vec::new()));
}

const DOMINANT: Quality = Quality::DominantSeventh;

fn chord(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).expect("a note name"), quality)
}

/// A piece of the corpus up to a bar, sliced, with the search run on it with the setting on and off.
struct Piece {
    score: Score,
    slices: Vec<Slice>,
    without: Analysis,
}

impl Piece {
    fn bar_range(&self, number: &str) -> std::ops::Range<usize> {
        let index = self.score.measures.iter().position(|m| m.number == number).expect("the bar exists");
        let start = self.score.measures[index].start;
        let end = self.score.measures.get(index + 1).map_or(f64::INFINITY, |m| m.start);
        let first = self.slices.iter().position(|s| s.start >= start - 1e-6).unwrap_or(self.slices.len());
        let last = self.slices.iter().position(|s| s.start >= end - 1e-6).unwrap_or(self.slices.len());
        first..last
    }

    fn slices_of(&self, number: &str) -> std::ops::Range<usize> {
        match number {
            "" => 0..self.slices.len(),
            number => self.bar_range(number),
        }
    }

    /// Returns the slices of bar `number` (every slice where it is empty) where the search without the setting holds
    /// `chord` and the search with it does not.
    fn lost(&self, with: &Analysis, chord: Chord, number: &str) -> Vec<usize> {
        self.slices_of(number)
            .filter(|&at| holds(&self.without, at, chord) && !holds(with, at, chord))
            .collect()
    }
}

/// Reports whether a history the search stored at slice `at` holds `chord`.
fn holds(analysis: &Analysis, at: usize, chord: Chord) -> bool {
    let layers = &analysis.layers;
    let Some(ranking) = layers.key.rankings().nth(at) else { return false };
    (0..ranking.len()).any(|position| layers.segment(ranking.get(position)).heard.chord == chord)
}

/// Runs `check` on the piece `id` up to the end of bar `last` (the whole piece where it is empty), with the search
/// run with `texture_entry` on, or returns `None` where the corpus is absent.
fn checked_on<T>(id: &str, last: &str, check: impl Fn(&Piece, &Analysis, &OfferConfig) -> T) -> Option<T> {
    let manifest = corpus_manifest()?;
    let score = read_piece(&manifest, id);
    let end = score.measures.iter().position(|m| m.number == last).and_then(|i| score.measures.get(i + 1));
    let score = score.heard_until(end.map_or(score.end(), |m| m.start));
    let slices = slice_score(&score);
    let (rules, off) = listener_states_setup();
    let mut on = off.clone();
    harmo::offers::settings::set_setting(&mut on, "texture_entry", 1.0);
    let without = analyze(&slices, &rules, &off.engine);
    let with = analyze(&slices, &rules, &on.engine);
    let piece = Piece { score, slices, without };
    Some(check(&piece, &with, &on))
}
