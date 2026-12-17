//! The properties of decision 9's pedal case (docs/design/listener-state.md, "What is left to decision 9 over a
//! held bass"): a held bass that is the root of the chord stated over it is no pedal of the chord held
//! (`listener_pedal_root`), with the open point, the chord held kept only over its own root, as a variant
//! (`listener_pedal_own_root`). Each is checked on the real score. They read the corpus in `data/` and pass
//! without it.

use crate::common::{corpus_manifest, read_piece};
use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::condition::change::Pedal;
use harmo::rules::chord::condition::{Ruled, hear_by};
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::theory::chord::{Chord, Quality};

/// The dominant sevenths over pedals that the trial of chord skips lost, by piece and bar.
const OVER_PEDALS: [(&str, &str, &str); 3] = [
    ("variations-and-grounds-mozart-wolfgang-amadeus-k265", "302", "G"),
    (
        "openscore-liedercorpus-reichardt-louise-zwolf-gesange-op-3-09-hier-liegt-ein-spielmann-begraben",
        "5",
        "A",
    ),
    ("quartets-haydn-franz-joseph-op20-no1-2", "2", "Bb"),
];

/// A cadential six-four going to V over a held bass, by piece, the bar of the six-four, the tonic and its mode: in
/// K. 265, m. 16, C–E over G3 on the downbeat, then B3–D5 over the G3 held.
const CADENTIAL_SIX_FOUR: (&str, &str, &str, Quality) =
    ("variations-and-grounds-mozart-wolfgang-amadeus-k265", "16", "C", Quality::Major);

#[test]
fn the_tonic_held_through_a_cadential_six_four_goes_on_over_the_held_bass_with_any_held_bass_a_pedal() {
    assert_eq!(tonic_after_six_four(Pedal::AnyHeldBass).map(|heard| heard.is_ok()), Some(true));
}

#[test]
fn the_tonic_held_through_a_cadential_six_four_leaves_play_once_the_dominant_is_whole() {
    assert_eq!(
        tonic_after_six_four(Pedal::NotRootOfOther).map(|heard| heard.err()),
        Some(Some(Ruled::ChangeOverRoot))
    );
}

#[test]
fn the_dominant_sevenths_over_pedals_are_still_held() {
    assert_eq!(ruled_over_pedals(Pedal::NotRootOfOther), Vec::<String>::new());
}

#[test]
fn the_dominant_sevenths_over_pedals_are_still_held_where_the_chord_held_needs_its_own_root() {
    assert_eq!(ruled_over_pedals(Pedal::OwnRootOnly), Vec::<String>::new());
}

/// Hears the tonic from the bar of the cadential six-four up to the slice where the dominant is whole over the
/// held bass, or `None` where the corpus is absent.
fn tonic_after_six_four(pedal: Pedal) -> Option<Result<ChordListening, Ruled>> {
    let (id, bar, tonic, quality) = CADENTIAL_SIX_FOUR;
    checked_on(id, |piece| {
        let start = piece.bar_start(bar);
        let end = piece.bar_start(&(bar.parse::<u32>().unwrap() + 1).to_string());
        hear_through(&piece.slices, chord_on(tonic, quality), start..end, pedal)
    })
}

/// Returns the dominant sevenths over pedals that the notes of their bar rule out, with why.
fn ruled_over_pedals(pedal: Pedal) -> Vec<String> {
    OVER_PEDALS
        .iter()
        .filter_map(|&(id, bar, root)| {
            checked_on(id, |piece| {
                let span =
                    piece.bar_start(bar)..piece.bar_start(&(bar.parse::<u32>().unwrap() + 1).to_string());
                let chord = chord_on(root, Quality::DominantSeventh);
                hear_through(&piece.slices, chord, span, pedal).err().map(|why| format!("{id} {bar} {why:?}"))
            })
            .flatten()
        })
        .collect()
}

/// A piece of the corpus, sliced.
struct Piece {
    score: Score,
    slices: Vec<Slice>,
}

impl Piece {
    fn bar_start(&self, number: &str) -> usize {
        let start = self.score.measures.iter().find(|m| m.number == number).expect("the bar exists").start;
        self.slices.iter().position(|s| s.start >= start - 1e-6).expect("a slice begins in the bar")
    }
}

/// Hears a chord whose segment opens at the first slice of `slices_heard`, slice by slice through the rest, with
/// the pedal test given.
fn hear_through(
    slices: &[Slice],
    chord: Chord,
    slices_heard: std::ops::Range<usize>,
    pedal: Pedal,
) -> Result<ChordListening, Ruled> {
    let (mut listening, mut members_heard) = (ChordListening::default(), 0);
    let first = slices_heard.start;
    for index in slices_heard.filter(|&i| i < slices.len()) {
        members_heard |= members_sounding(chord, &slices[index]);
        let mut context = ChordSliceContext::at(slices, index, chord, index == first);
        context.members_heard = members_heard;
        listening = hear_by(&context, listening, pedal)?;
    }
    Ok(listening)
}

fn chord_on(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).expect("a note name"), quality)
}

/// Runs `check` on the piece, or returns `None` where the corpus is absent.
fn checked_on<T>(id: &str, check: impl Fn(&Piece) -> T) -> Option<T> {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: {id} not checked");
        return None;
    };
    let score = read_piece(&manifest, id);
    let slices = slice_score(&score);
    Some(check(&Piece { score, slices }))
}
