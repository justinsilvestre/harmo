//! The properties of step 4 of the texture's build order (docs/design/listener-state.md, "Build order"): the test
//! of a change read from the notes heard (`texture_change`, decision 38), each checked on the real score. They read
//! the corpus in `data/` and pass without it.

use crate::common::{corpus_manifest, read_piece};
use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::pitch::tpc_from_name;
use harmo::rules::chord::condition::change::heard::{Ahead, Texture};
use harmo::rules::chord::condition::{Ruled, hear};
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::score::texture::TextureAnalysis;
use harmo::theory::chord::{Chord, Quality};

const WTC_1: &str = "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-01";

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

/// A minor is held from m. 20, which C major and C7 hold over C3: where it is held from m. 19, the G3 there rules
/// it out.
#[test]
fn a_minor_from_wtc_i_1_m20_and_c_major_from_m19_leave_play_at_the_bar_line_of_m21() {
    let checked = checked_on(WTC_1, |piece, analysis| {
        let bar = piece.bar_start("21");
        [("A", Quality::Minor, "20"), ("C", Quality::Major, "19")].iter().all(|&(root, quality, from)| {
            let (chord, from) = (chord_on(root, quality), piece.bar_start(from));
            hear_through(&piece.slices, chord, from..bar, Some(analysis)).is_ok()
                && hear_through(&piece.slices, chord, from..bar + 1, Some(analysis))
                    == Err(Ruled::ChangeByLeap)
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn read_from_the_notes_sounding_a_minor_and_c_major_go_on_at_the_bar_line_of_wtc_i_1_m21() {
    let checked = checked_on(WTC_1, |piece, _| {
        let bar = piece.bar_start("21");
        [("A", Quality::Minor, "20"), ("C", Quality::Major, "19")].iter().all(|&(root, quality, from)| {
            let (chord, from) = (chord_on(root, quality), piece.bar_start(from));
            hear_through(&piece.slices, chord, from..bar + 1, None).is_ok()
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn the_dominant_sevenths_over_pedals_are_still_held() {
    let ruled: Vec<String> = OVER_PEDALS
        .iter()
        .filter_map(|&(id, bar, root)| {
            checked_on(id, |piece, analysis| {
                let span =
                    piece.bar_start(bar)..piece.bar_start(&(bar.parse::<u32>().unwrap() + 1).to_string());
                let chord = chord_on(root, Quality::DominantSeventh);
                hear_through(&piece.slices, chord, span, Some(analysis))
                    .err()
                    .map(|why| format!("{id} {bar} {why:?}"))
            })
            .flatten()
        })
        .collect();
    assert!(ruled.is_empty(), "ruled out: {ruled:?}");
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

/// Hears a chord whose segment opens at the first slice of `slices_heard`, slice by slice through the rest, the
/// test of a change reading the notes `analysis` hears where it is given.
fn hear_through(
    slices: &[Slice],
    chord: Chord,
    slices_heard: std::ops::Range<usize>,
    analysis: Option<&TextureAnalysis>,
) -> Result<ChordListening, Ruled> {
    let (mut listening, mut members_heard) = (ChordListening::default(), 0);
    let first = slices_heard.start;
    for index in slices_heard.filter(|&i| i < slices.len()) {
        members_heard |= members_sounding(chord, &slices[index]);
        let mut context = ChordSliceContext::at(slices, index, chord, index == first);
        context.members_heard = members_heard;
        let ahead = analysis.map(|analysis| Ahead::at(analysis, slices, index));
        let texture = analysis.zip(ahead.as_ref()).map(|(analysis, ahead)| Texture {
            analysis,
            ahead,
            chord_began: first,
        });
        listening = hear(&context, listening, None, texture.as_ref())?;
    }
    Ok(listening)
}

fn chord_on(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).expect("a note name"), quality)
}

/// Runs `check` on the piece and its analysis, or returns `None` where the corpus is absent.
fn checked_on<T>(id: &str, check: impl Fn(&Piece, &TextureAnalysis) -> T) -> Option<T> {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: {id} not checked");
        return None;
    };
    let score = read_piece(&manifest, id);
    let slices = slice_score(&score);
    let piece = Piece { score, slices };
    let analysis = TextureAnalysis::new(&piece.slices);
    Some(check(&piece, &analysis))
}
