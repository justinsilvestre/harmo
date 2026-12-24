//! Tests the text of RESULTS.md and the checks on the sentences whose wording depends on the figures.

use super::figures::Figures;
use super::markdown::text::document;

fn figures() -> Figures {
    Figures {
        rows: [[66.5, 12.0, 13.5, 0.0, 8.0], [48.2, 14.0, 18.9, 0.0, 18.9], [75.9, 10.4, 9.7, 0.0, 4.0]],
        end_offered: 1.45,
        two_bars_offered: 3.05,
        end_acceptable: 92.0,
        two_bars_acceptable: 91.6,
        tune_pieces: 975,
        test_pieces: 60,
        test_right: 63.9,
        test_unexplained: 8.6,
        no_key: 1.0,
        no_chord: 5.3,
        agreement_pieces: 150,
        both_offered: [72.9, 38.0, 28.9],
        shared: [90.7, 92.8],
        thin: 6.6,
        thin_acceptable: 81.6,
        elsewhere_acceptable: 93.7,
        test_exact: 57.1,
        comparison: vec![("WiR".into(), 61.2, Some(56.4)), ("MPS".into(), 65.6, None)],
        published: 1,
        higher_than_published: 1,
    }
}

fn fails(change: impl FnOnce(&mut Figures)) -> bool {
    let mut f = figures();
    change(&mut f);
    f.check().is_err()
}

#[test]
fn fills_the_text_with_whole_percentages() {
    let text = document(&figures());
    assert!(
        text.contains("| Every reading it offers at the end of the piece | 48% | 14% | 19% | 0% | 19% |")
    );
    assert!(text.contains("offered at the end is 64% right and 9% unexplained"));
    assert!(text.contains("both their keys for 73% of the music, both their chords for 38%"));
}

#[test]
fn names_the_mean_numbers_offered() {
    let text = document(&figures());
    assert!(text.contains(
        "| The best of the readings it offers at the end of the piece, 1.4 on average | 66% | 12% | 14% | 0% | 8% |"
    ));
    assert!(text.contains(
        "| The best of the readings it offers two bars after each moment, 3.0 on average | 76% | 10% | 10% | 0% | 4% |"
    ));
}

#[test]
fn names_how_often_a_good_reading_is_offered_at_both_points() {
    let text = document(&figures());
    assert!(
        text.contains("acceptable for 92.0% of the music at the end of the piece, and for 91.6% two bars")
    );
}

#[test]
fn calls_no_reading_the_engine_s_answer() {
    let text = document(&figures()).to_lowercase();
    for phrase in ["main answer", "final reading", "its answer", "top reading", "best reading"] {
        assert!(!text.contains(phrase), "{phrase}");
    }
}

#[test]
fn has_only_the_sections_of_the_page() {
    let text = document(&figures());
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with('#')).collect();
    assert_eq!(
        headings,
        ["# Results", "## How good the readings are", "## Where it is weak", "## How these figures are made"]
    );
}

#[test]
fn accepts_figures_that_support_every_sentence() {
    assert_eq!(figures().check(), Ok(()));
}

#[test]
fn refuses_to_blame_the_chord_when_the_key_fails_as_often() {
    assert!(fails(|f| f.no_key = 6.0));
}

#[test]
fn refuses_to_call_some_readings_poor_when_few_are_unexplained() {
    assert!(fails(|f| f.rows[1][4] = 5.0));
}

#[test]
fn refuses_to_say_it_does_as_well_at_both_points_when_it_loses_good_readings() {
    assert!(fails(|f| f.end_acceptable = 86.4));
}

#[test]
fn refuses_to_say_it_often_offers_one_view_when_it_offers_both() {
    assert!(fails(|f| f.both_offered[2] = 60.0));
}
