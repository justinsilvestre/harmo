//! Where the bass's line rests just before a bass struck under another chord, the bass before is read from the
//! bass's own line, not from the lowest note of the slice before, whatever line sounds it (decision 9 of
//! docs/design/listener-state.md, `listener_bass_after_rest`). Checked on the real scores at places where the left
//! hand rests while the melody runs on.

use crate::common::corpus_manifest;
use harmo::rules::chord::condition::change::{AfterRest, bass_before};
use harmo::score::slicing::slice_score;

/// Beethoven's WoO 73, m. 17: the left hand's A3–E♭4–F4 rests on beat 2 and is struck again on beat 4, under the
/// melody's run up to C6.
const WOO_73: (&str, f64) = ("variations-and-grounds-beethoven-ludwig-van-woo-73", 67.0);

/// Mozart's K. 279/iii, m. 26: the left hand rests from the D4 of m. 24 through m. 25 and enters on C4 under the
/// melody's E5.
const K_279: (&str, f64) = ("piano-sonatas-mozart-wolfgang-amadeus-k279-3", 51.0);

/// Beethoven's op. 59 no. 2/iv, m. 3: the cello's C3 rests on beat 4 and is struck again on its second half,
/// under the first violin's C6 and D6, over a pedal C.
const OP_59_2: (&str, f64) = ("quartets-beethoven-ludwig-van-op059-no2-4", 11.5);

/// Returns the pitch of the bass before the bass struck at the place, read as `after_rest` reads it, or `None`
/// without the corpus or where no note is read.
fn before_at((id, start): (&str, f64), after_rest: AfterRest) -> Option<i32> {
    let manifest = corpus_manifest()?;
    let score = crate::common::read_piece(&manifest, id);
    let slices = slice_score(&score);
    let index = slices.iter().position(|slice| (slice.start - start).abs() < 1e-6)?;
    let bass = slices[index].bass()?;
    bass_before(&slices, index, bass, after_rest).map(|note| note.midi)
}

#[test]
fn a_bass_struck_again_after_a_rest_at_its_pitch_is_held() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(WOO_73, AfterRest::SamePitch), Some(57));
    }
}

#[test]
fn a_bass_entering_after_a_rest_at_a_new_pitch_is_approached_by_no_note() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(K_279, AfterRest::SamePitch), None);
    }
}

#[test]
fn a_bass_entering_after_a_rest_is_approached_by_no_note() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(WOO_73, AfterRest::NoNote), None);
    }
}

#[test]
fn without_the_setting_the_bass_before_is_the_melodys_note() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(WOO_73, AfterRest::SliceBefore), Some(83));
    }
}

#[test]
fn a_bass_struck_again_after_a_rest_under_a_melody_is_approached_by_no_note() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(OP_59_2, AfterRest::NoNote), None);
    }
}

#[test]
fn without_the_setting_the_bass_before_a_pedal_struck_again_is_the_melodys_note() {
    if corpus_manifest().is_some() {
        assert_eq!(before_at(OP_59_2, AfterRest::SliceBefore), Some(84));
    }
}
