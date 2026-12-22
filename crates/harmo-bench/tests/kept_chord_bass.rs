//! The bass moves within a chord kept through another chord the notes state, the kept chord returns complete over its
//! root struck in the bass under a suspension, and a cadential six-four is settled by its dominant
//! (docs/design/listener-state.md, decision 9), checked on the real scores.
//! It reads the corpus in `data/` and passes without it.

use crate::common::offered_settled;
use harmo::pitch::tpc_from_name;
use harmo::theory::chord::{Chord, Quality};

/// Beethoven, op. 132/iii, m. 94: F2 is struck on the second half of beat 1 under C–C–A while G5 is suspended to F5 on
/// beat 2. F major arrives there though G still sounds, and is offered from the downbeat, over C3.
#[test]
fn f_major_arrives_over_its_root_under_the_suspended_g_of_op132_iii_m94() {
    let Some(offered) = offered_settled("quartets-beethoven-ludwig-van-op132-3", Some("97"), ("94", 1.0))
    else {
        return;
    };
    let f_major = Chord::new(tpc_from_name("F").unwrap(), Quality::Major);
    assert!(offered.iter().any(|label| label.chord() == f_major));
}

/// Jaëll, À toi, m. 29: the bass arpeggiates E♭2–B♭2–G3–B♭2 while C5 over E♭–G states C minor from the second half of
/// beat 1. E♭ dominant seventh goes on over the arpeggiation and is offered from the downbeat.
#[test]
fn e_flat_seventh_goes_on_over_its_arpeggiated_bass_of_jaell_a_toi_m29() {
    let id = "openscore-liedercorpus-jaell-marie-4-melodies-1-a-toi";
    let Some(offered) = offered_settled(id, Some("33"), ("29", 1.0)) else { return };
    let dominant = Chord::new(tpc_from_name("Eb").unwrap(), Quality::DominantSeventh);
    assert!(offered.iter().any(|label| label.chord() == dominant));
}

/// Monteverdi, Madrigals Book 4 no. 15, m. 68: C–C–G–A over C3 is F major over its fifth, its F struck on beat 4, and
/// goes on to C major over the same C. F major is offered from the downbeat.
#[test]
fn the_six_four_before_c_major_is_offered_at_m68_of_madrigal_4_15() {
    let id = "early-choral-monteverdi-claudio-madrigals-book-4-15";
    let Some(offered) = offered_settled(id, Some("71"), ("68", 1.0)) else { return };
    let f_major = Chord::new(tpc_from_name("F").unwrap(), Quality::Major);
    assert!(offered.iter().any(|label| label.chord() == f_major));
}

/// Mozart, K. 576/ii, m. 60: D over the A pedal on beat 3 is a neighbor chord between two statements of A major, and its
/// F♯5, struck again on the last sixteenth, leaps on to D♯5. A major goes on through it and is offered at the second
/// sixteenth of beat 3, where one expert hears it.
#[test]
fn a_major_goes_on_through_the_leaping_notes_of_d_over_its_pedal_at_m60_of_k576_2() {
    let id = "piano-sonatas-mozart-wolfgang-amadeus-k576-2";
    let Some(offered) = offered_settled(id, Some("63"), ("60", 3.25)) else { return };
    let a_major = Chord::new(tpc_from_name("A").unwrap(), Quality::Major);
    assert!(offered.iter().any(|label| label.chord() == a_major));
}
