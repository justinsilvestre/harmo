//! The properties of step 2 of the texture's build order (docs/design/listener-state.md, "Build order"): the kinds
//! of nonchord tone read within the implied voices the texture hears (`texture_kinds`), each checked on the real
//! score. They read the corpus in `data/` and pass without it.

use crate::common::{corpus_manifest, read_piece};
use harmo::engine::chord::hooks::{ChordSliceContext, members_sounding};
use harmo::engine::chord::listening::ChordListening;
use harmo::heard::lagged_slice;
use harmo::pitch::{pitch_class, tpc_from_name};
use harmo::rules::chord::condition::{Ruled, hear};
use harmo::rules::chord::ornament_figure::LOOK_AHEAD;
use harmo::score::lines::{Adjacent, previous_in_line};
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, SliceNote, slice_score};
use harmo::score::texture::TextureAnalysis;
use harmo::theory::chord::{Chord, Quality};

const WOO_73: &str = "variations-and-grounds-beethoven-ludwig-van-woo-73";

/// Pieces whose accompaniments play figures.
const FIGURED: [&str; 5] = [
    "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-01",
    "piano-sonatas-beethoven-ludwig-van-op014-no1-1",
    "piano-sonatas-mozart-wolfgang-amadeus-k284-3",
    "piano-sonatas-mozart-wolfgang-amadeus-k279-1",
    WOO_73,
];

#[test]
fn the_b_flats_of_woo_73_m65_read_in_their_voice_rule_out_no_chord_on_f() {
    let kept = checked_on(WOO_73, |piece, hearing| {
        let bar = piece.bar_start("65")..piece.bar_start("66");
        [Quality::Major, Quality::DominantSeventh].iter().all(|&quality| {
            hear_through(&piece.slices, chord_on("F", quality), bar.clone(), Some(hearing)).is_ok()
        })
    });
    assert_eq!(kept, Some(true));
}

#[test]
fn read_along_their_line_the_b_flats_of_woo_73_m65_rule_out_the_chord_on_f() {
    let ruled = checked_on(WOO_73, |piece, _| {
        let bar = piece.bar_start("65")..piece.bar_start("66");
        hear_through(&piece.slices, chord_on("F", Quality::Major), bar, None).is_err()
    });
    assert_eq!(ruled, Some(true));
}

#[test]
fn a_chord_ruled_out_by_a_note_struck_again_is_still_ruled_out() {
    let kept: Vec<String> = FIGURED
        .iter()
        .filter_map(|id| checked_on(id, |piece, hearing| piece.kept_over_note_struck_again(hearing)))
        .flatten()
        .collect();
    assert!(kept.is_empty(), "kept over a note struck again: {kept:?}");
}

/// A piece of the corpus, sliced.
struct Piece {
    id: String,
    score: Score,
    slices: Vec<Slice>,
}

impl Piece {
    fn bar_start(&self, number: &str) -> usize {
        let start = self.score.measures.iter().find(|m| m.number == number).expect("the bar exists").start;
        self.slices.iter().position(|s| s.start >= start - 1e-6).expect("a slice begins in the bar")
    }

    /// Returns the places where a triad opening at a slice is ruled out, read along the lines, for a note outside
    /// it struck there that comes by the same tone, in its written line or in its implied voice, but is kept
    /// through the look-ahead when the notes are read within implied voices.
    fn kept_over_note_struck_again(&self, hearing: &TextureAnalysis) -> Vec<String> {
        let slices = &self.slices;
        let mut kept = Vec::new();
        for at in 0..slices.len() {
            let report = lagged_slice(slices, at, LOOK_AHEAD);
            let again: Vec<&SliceNote> = slices[at]
                .notes
                .iter()
                .filter(|n| is_struck_again(slices, hearing, (at, n), report))
                .collect();
            for chord in triads().filter(|c| again.iter().any(|n| !is_member(*c, n))) {
                let ruled_now = hear_through(slices, chord, at..at + 1, None) == Err(Ruled::NoKind);
                let through = at..lagged_slice(slices, at, LOOK_AHEAD) + 1;
                if ruled_now && hear_through(slices, chord, through, Some(hearing)).is_ok() {
                    kept.push(format!("{} {} {:?}", self.id, slices[at].start, chord));
                }
            }
        }
        kept
    }
}

/// Reports whether a note struck at slice `at` comes by the same tone, in its written line or, at a return of a
/// figure, in its implied voice as heard by slice `report`.
fn is_struck_again(
    slices: &[Slice],
    hearing: &TextureAnalysis,
    (at, note): (usize, &SliceNote),
    report: usize,
) -> bool {
    let in_line = match previous_in_line(slices, at, note) {
        Adjacent::Note { slice, index } => slices[slice].notes[index].midi == note.midi,
        _ => false,
    };
    let in_voice = hearing.previous_in_voice((at, note), report).is_some_and(|v| v.note.midi == note.midi);
    note.attacked && (in_line || in_voice)
}

/// Hears a chord whose segment opens at the first slice of `slices_heard`, slice by slice through the rest.
fn hear_through(
    slices: &[Slice],
    chord: Chord,
    slices_heard: std::ops::Range<usize>,
    voices: Option<&TextureAnalysis>,
) -> Result<ChordListening, Ruled> {
    let (mut listening, mut members_heard) = (ChordListening::default(), 0);
    let first = slices_heard.start;
    for index in slices_heard.filter(|&i| i < slices.len()) {
        members_heard |= members_sounding(chord, &slices[index]);
        let mut context = ChordSliceContext::at(slices, index, chord, index == first);
        context.members_heard = members_heard;
        listening = hear(&context, listening, voices, None)?;
    }
    Ok(listening)
}

fn chord_on(root: &str, quality: Quality) -> Chord {
    Chord::new(tpc_from_name(root).expect("a note name"), quality)
}

/// Every major and minor triad, spelled with roots from F♭ to B♯.
fn triads() -> impl Iterator<Item = Chord> {
    let roots = ["C", "G", "D", "A", "E", "B", "F#", "C#", "F", "Bb", "Eb", "Ab", "Db", "Gb"];
    roots.into_iter().flat_map(|root| [Quality::Major, Quality::Minor].map(|q| chord_on(root, q)))
}

fn is_member(chord: Chord, note: &SliceNote) -> bool {
    chord.members().any(|m| pitch_class(m) == pitch_class(note.tpc))
}

/// Runs `check` on the piece and its hearing, or returns `None` where the corpus is absent.
fn checked_on<T>(id: &str, check: impl Fn(&Piece, &TextureAnalysis) -> T) -> Option<T> {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: {id} not checked");
        return None;
    };
    let score = read_piece(&manifest, id);
    let slices = slice_score(&score);
    let piece = Piece { id: id.to_string(), score, slices };
    let hearing = TextureAnalysis::new(&piece.slices);
    Some(check(&piece, &hearing))
}
