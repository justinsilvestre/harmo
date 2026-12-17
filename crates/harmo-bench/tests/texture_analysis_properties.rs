//! The properties of the texture's analysis (`harmo::score::texture`) that docs/design/listener-state.md gives in
//! steps 1 and 6 of the texture's build order, each checked on the real score, and the check that nothing found at
//! a slice depends on notes after its report point. They read the corpus in `data/` and pass without it.

use crate::common::{corpus_manifest, read_piece};
use harmo::heard::lagged_slice;
use harmo::pitch::pitch_class;
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::score::texture::{TextureAnalysis, TextureNote, Why};

const WTC_1: &str = "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-01";
const OP_14_1: &str = "piano-sonatas-beethoven-ludwig-van-op014-no1-1";
const K_284_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k284-3";
const K_279_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-1";
const K_279_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-3";
const MONTEVERDI: &str = "early-choral-monteverdi-claudio-madrigals-book-4-11";

/// The report point the listener offers its readings at, two quarter notes after the slice.
const LAG: f64 = 2.0;

#[test]
fn f_a_and_c_are_found_over_f2_at_the_fourth_and_fifth_sixteenths_of_each_half_bar_of_wtc_i_1_m21() {
    let checked = checked_on(WTC_1, |piece, analysis| {
        let at = |beat: f64| piece.slice_at("21", beat);
        let places = [1.75, 2.0, 3.75, 4.0].map(at);
        places.iter().all(|&slice| {
            let found = piece.found(analysis, slice);
            let lowest = found.iter().map(|h| h.note.midi).min();
            [5, 9, 0].iter().all(|pc| has_pitch_class(&found, *pc)) && lowest == Some(41)
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_c_is_found_in_op_14_no_1_i_m77() {
    let checked = checked_on(OP_14_1, |piece, analysis| {
        piece.slices_of("77").all(|slice| !has_pitch_class(&piece.found(analysis, slice), 0))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_d_is_found_with_the_g3_of_k_284_iii_m189() {
    let checked = checked_on(K_284_3, |piece, analysis| {
        piece.slices_of("189").all(|slice| {
            let found = piece.found(analysis, slice);
            !(found.iter().any(|h| h.note.midi == 55) && has_pitch_class(&found, 2))
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn d4_is_found_through_f_sharp_4_a4_f_sharp_4_in_k_284_iii_m188() {
    let checked = checked_on(K_284_3, |piece, analysis| {
        [1.25, 1.5, 1.75]
            .iter()
            .all(|&beat| piece.found(analysis, piece.slice_at("188", beat)).iter().any(|h| h.note.midi == 62))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn the_g3_of_k_279_i_m4_is_not_found_in_m8() {
    let checked = checked_on(K_279_1, |piece, analysis| {
        let struck_in_m4 = piece.bar_start("4")..piece.bar_start("5");
        let is_g3 = |h: &TextureNote| {
            matches!(h.why, Why::ImpliedVoice { struck, .. } if struck_in_m4.contains(&struck))
                && h.note.midi == 55
        };
        piece.slices_of("8").all(|slice| !piece.found(analysis, slice).iter().any(is_g3))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_struck_in_k_279_i_m75_is_found_past_the_bar_line_of_m76() {
    let checked = checked_on(K_279_1, |piece, analysis| {
        let bar = piece.bar_start("76");
        let struck_before =
            |h: &TextureNote| matches!(h.why, Why::ImpliedVoice { struck, .. } if struck < bar);
        piece.slices_of("76").all(|slice| !piece.found(analysis, slice).iter().any(struck_before))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_of_the_bass_of_the_monteverdi_madrigal_is_found_past_its_end_in_mm_10_to_12() {
    let checked = checked_on(MONTEVERDI, |piece, analysis| {
        piece.bass_not_held_past_its_end(analysis, ["10", "11", "12"])
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_of_the_bass_of_wtc_i_1_is_found_past_its_end_in_mm_18_to_21() {
    let checked = checked_on(WTC_1, |piece, analysis| {
        piece.bass_not_held_past_its_end(analysis, ["18", "19", "20", "21"])
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn d_f_and_a_are_found_together_at_the_a4_of_k_279_iii_m83_with_chord_skips() {
    let checked = checked_with_chord_skips(K_279_3, |piece, analysis| {
        let found = piece.found(analysis, piece.slice_at("83", 1.5));
        [2, 5, 9].iter().all(|pc| has_pitch_class(&found, *pc))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn nothing_found_at_a_slice_depends_on_notes_after_its_report_point() {
    let checked = [WTC_1, OP_14_1, K_279_1, K_279_3, K_284_3].iter().map(|id| {
        checked_on(id, |piece, analysis| {
            let slices = &piece.slices[..piece.slices.len().min(600)];
            let analysis_with_skips = TextureAnalysis::reading_chord_skips(&piece.slices, true);
            (0..slices.len()).all(|at| {
                let report = lagged_slice(slices, at, LAG);
                [(false, analysis), (true, &analysis_with_skips)].iter().all(|(chord_skip, analysis)| {
                    let early_analysis =
                        TextureAnalysis::reading_chord_skips(&slices[..=report], *chord_skip);
                    let early = early_analysis.notes_at(&slices[..=report], at, report);
                    summary(&early) == summary(&analysis.notes_at(slices, at, report))
                })
            })
        })
    });
    assert!(checked.collect::<Option<Vec<bool>>>().is_none_or(|all| all.iter().all(|&same| same)));
}

/// A piece of the corpus, sliced.
struct Piece {
    score: Score,
    slices: Vec<Slice>,
}

impl Piece {
    fn found(&self, analysis: &TextureAnalysis, at: usize) -> Vec<TextureNote> {
        analysis.notes_at(&self.slices, at, lagged_slice(&self.slices, at, LAG))
    }

    fn bar_start(&self, number: &str) -> usize {
        let start = self.score.measures.iter().find(|m| m.number == number).expect("the bar exists").start;
        self.slices.iter().position(|s| s.start >= start - 1e-6).expect("a slice begins in the bar")
    }

    /// Returns the slice that begins at `beat`, counted in quarter notes from 1, of bar `number`.
    fn slice_at(&self, number: &str, beat: f64) -> usize {
        let start = self.slices[self.bar_start(number)].start + beat - 1.0;
        self.slices.iter().position(|s| (s.start - start).abs() < 1e-6).expect("a slice begins at the beat")
    }

    fn slices_of<'a>(&'a self, number: &'a str) -> impl Iterator<Item = usize> + 'a {
        let measure = self.slices[self.bar_start(number)].measure;
        (0..self.slices.len()).filter(move |&i| self.slices[i].measure == measure)
    }

    /// Reports whether no note of the line that sounds the lowest note at the first bar named is found after it
    /// stops, in the bars named.
    fn bass_not_held_past_its_end<const N: usize>(
        &self,
        analysis: &TextureAnalysis,
        bars: [&str; N],
    ) -> bool {
        let first = &self.slices[self.bar_start(bars[0])];
        let bass = first.notes.first().map(|n| (n.part, n.voice)).expect("the bar sounds a note");
        let is_bass_voice = |h: &TextureNote| {
            (h.note.part, h.note.voice) == bass && matches!(h.why, Why::ImpliedVoice { .. })
        };
        bars.iter()
            .flat_map(|bar| self.slices_of(bar))
            .all(|slice| !self.found(analysis, slice).iter().any(is_bass_voice))
    }
}

/// Runs `check` on the piece's analysis, or returns `None` where the corpus is absent.
fn checked_on(id: &str, check: impl Fn(&Piece, &TextureAnalysis) -> bool) -> Option<bool> {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the analysis of {id} not checked");
        return None;
    };
    let score = read_piece(&manifest, id);
    let slices = slice_score(&score);
    let piece = Piece { score, slices };
    Some(check(&piece, &TextureAnalysis::new(&piece.slices)))
}

/// Runs `check` on the piece's analysis with chord skips, or returns `None` where the corpus is absent.
fn checked_with_chord_skips(id: &str, check: impl Fn(&Piece, &TextureAnalysis) -> bool) -> Option<bool> {
    checked_on(id, |piece, _| check(piece, &TextureAnalysis::reading_chord_skips(&piece.slices, true)))
}

fn has_pitch_class(found: &[TextureNote], pc: u8) -> bool {
    found.iter().any(|h| pitch_class(h.note.tpc) == pc)
}

/// The notes found, each by its pitch, line and why, in a fixed order.
fn summary(found: &[TextureNote]) -> Vec<(i32, u16, u16, String)> {
    let mut notes: Vec<_> =
        found.iter().map(|h| (h.note.midi, h.note.part, h.note.voice, format!("{:?}", h.why))).collect();
    notes.sort();
    notes
}
