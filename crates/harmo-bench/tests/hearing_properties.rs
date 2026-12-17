//! The properties of the texture's hearing (`harmo::score::texture`) that docs/design/listener-state.md gives in
//! step 1 of the texture's build order, each checked on the real score, and the check that nothing heard at a
//! slice depends on notes after its report point. They read the corpus in `data/` and pass without it.

use crate::common::{corpus_manifest, read_piece};
use harmo::heard::lagged_slice;
use harmo::pitch::pitch_class;
use harmo::score::model::Score;
use harmo::score::slicing::{Slice, slice_score};
use harmo::score::texture::{AloneTest, HeardNote, Hearing, Why};

const WTC_1: &str = "keyboard-other-bach-johann-sebastian-the-well-tempered-clavier-i-01";
const OP_14_1: &str = "piano-sonatas-beethoven-ludwig-van-op014-no1-1";
const K_284_3: &str = "piano-sonatas-mozart-wolfgang-amadeus-k284-3";
const K_279_1: &str = "piano-sonatas-mozart-wolfgang-amadeus-k279-1";
const MONTEVERDI: &str = "early-choral-monteverdi-claudio-madrigals-book-4-11";

/// The report point the listener offers its readings at, two quarter notes after the slice.
const LAG: f64 = 2.0;

/// The readings of the test that a line moves on its own checked: (a) and (b) together.
const OPTIONS: [u8; 1] = [3];

#[test]
fn f_a_and_c_are_heard_over_f2_at_the_fourth_and_fifth_sixteenths_of_each_half_bar_of_wtc_i_1_m21() {
    let checked = for_each_variant(WTC_1, |piece, hearing| {
        let at = |beat: f64| piece.slice_at("21", beat);
        let places = [1.75, 2.0, 3.75, 4.0].map(at);
        places.iter().all(|&slice| {
            let heard = piece.heard(hearing, slice);
            let lowest = heard.iter().map(|h| h.note.midi).min();
            [5, 9, 0].iter().all(|pc| has_pitch_class(&heard, *pc)) && lowest == Some(41)
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_c_is_heard_in_op_14_no_1_i_m77() {
    let checked = for_each_variant(OP_14_1, |piece, hearing| {
        piece.slices_of("77").all(|slice| !has_pitch_class(&piece.heard(hearing, slice), 0))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_d_is_heard_with_the_g3_of_k_284_iii_m189() {
    let checked = for_each_variant(K_284_3, |piece, hearing| {
        piece.slices_of("189").all(|slice| {
            let heard = piece.heard(hearing, slice);
            !(heard.iter().any(|h| h.note.midi == 55) && has_pitch_class(&heard, 2))
        })
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn d4_is_heard_through_f_sharp_4_a4_f_sharp_4_in_k_284_iii_m188() {
    let checked = for_each_variant(K_284_3, |piece, hearing| {
        [1.25, 1.5, 1.75]
            .iter()
            .all(|&beat| piece.heard(hearing, piece.slice_at("188", beat)).iter().any(|h| h.note.midi == 62))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn the_g3_of_k_279_i_m4_is_not_heard_in_m8() {
    let checked = for_each_variant(K_279_1, |piece, hearing| {
        let struck_in_m4 = piece.bar_start("4")..piece.bar_start("5");
        let is_g3 = |h: &HeardNote| {
            matches!(h.why, Why::ImpliedVoice { struck, .. } if struck_in_m4.contains(&struck))
                && h.note.midi == 55
        };
        piece.slices_of("8").all(|slice| !piece.heard(hearing, slice).iter().any(is_g3))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_struck_in_k_279_i_m75_is_heard_past_the_bar_line_of_m76() {
    let checked = for_each_variant(K_279_1, |piece, hearing| {
        let bar = piece.bar_start("76");
        let struck_before = |h: &HeardNote| matches!(h.why, Why::ImpliedVoice { struck, .. } if struck < bar);
        piece.slices_of("76").all(|slice| !piece.heard(hearing, slice).iter().any(struck_before))
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_of_the_bass_of_the_monteverdi_madrigal_is_heard_past_its_end_in_mm_10_to_12() {
    let checked = for_each_variant(MONTEVERDI, |piece, hearing| {
        piece.bass_unheard_past_its_end(hearing, ["10", "11", "12"])
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn no_note_of_the_bass_of_wtc_i_1_is_heard_past_its_end_in_mm_18_to_21() {
    let checked = for_each_variant(WTC_1, |piece, hearing| {
        piece.bass_unheard_past_its_end(hearing, ["18", "19", "20", "21"])
    });
    assert_eq!(checked, Some(true));
}

#[test]
fn nothing_heard_at_a_slice_depends_on_notes_after_its_report_point() {
    let checked = [WTC_1, OP_14_1, K_279_1, K_284_3].iter().map(|id| {
        for_each_variant(id, |piece, hearing| {
            let slices = &piece.slices[..piece.slices.len().min(600)];
            (0..slices.len()).all(|at| {
                let report = lagged_slice(slices, at, LAG);
                let heard_by_then = Hearing::new(&slices[..=report], hearing.variant);
                let early = heard_by_then.heard_at(&slices[..=report], at, report);
                summary(&early) == summary(&hearing.hearing.heard_at(slices, at, report))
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

/// The hearing of a piece under one variant.
struct VariantHearing {
    hearing: Hearing,
    variant: AloneTest,
}

impl Piece {
    fn heard(&self, hearing: &VariantHearing, at: usize) -> Vec<HeardNote> {
        hearing.hearing.heard_at(&self.slices, at, lagged_slice(&self.slices, at, LAG))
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

    /// Reports whether no note of the line that sounds the lowest note at the first bar named is heard after it
    /// stops, in the bars named.
    fn bass_unheard_past_its_end<const N: usize>(&self, hearing: &VariantHearing, bars: [&str; N]) -> bool {
        let first = &self.slices[self.bar_start(bars[0])];
        let bass = first.notes.first().map(|n| (n.part, n.voice)).expect("the bar sounds a note");
        let is_bass_voice =
            |h: &HeardNote| (h.note.part, h.note.voice) == bass && matches!(h.why, Why::ImpliedVoice { .. });
        bars.iter()
            .flat_map(|bar| self.slices_of(bar))
            .all(|slice| !self.heard(hearing, slice).iter().any(is_bass_voice))
    }
}

/// Runs `check` on the piece under each variant, or returns `None` where the corpus is absent.
fn for_each_variant(id: &str, check: impl Fn(&Piece, &VariantHearing) -> bool) -> Option<bool> {
    let Some(manifest) = corpus_manifest() else {
        eprintln!("no corpus in data/: the hearing of {id} not checked");
        return None;
    };
    let score = read_piece(&manifest, id);
    let slices = slice_score(&score);
    let piece = Piece { score, slices };
    let failing: Vec<u8> = OPTIONS
        .iter()
        .copied()
        .filter(|&bits| {
            let variant = AloneTest::from_setting(bits);
            let hearing = VariantHearing { hearing: Hearing::new(&piece.slices, variant), variant };
            !check(&piece, &hearing)
        })
        .collect();
    Some(failing.is_empty())
}

fn has_pitch_class(heard: &[HeardNote], pc: u8) -> bool {
    heard.iter().any(|h| pitch_class(h.note.tpc) == pc)
}

/// The notes heard, each by its pitch, line and why, in a fixed order.
fn summary(heard: &[HeardNote]) -> Vec<(i32, u16, u16, String)> {
    let mut notes: Vec<_> =
        heard.iter().map(|h| (h.note.midi, h.note.part, h.note.voice, format!("{:?}", h.why))).collect();
    notes.sort();
    notes
}
