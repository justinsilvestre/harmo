//! Tests the text of RESULTS.md and the checks on the sentences whose wording depends on the figures.

use super::closure::{CollectionClosure, Tally};
use super::figures::{Collection, Figures};
use super::markdown::text::document;

fn figures() -> Figures {
    Figures {
        rows: [[66.5, 12.0, 13.5, 0.0, 8.0], [48.2, 14.0, 18.9, 0.0, 18.9], [75.9, 10.4, 9.7, 0.0, 4.0]],
        end_offered: 1.45,
        two_bars_offered: 3.05,
        end_acceptable: 92.0,
        two_bars_acceptable: 91.6,
        standing: [7.7, 0.4, 78.6, 13.4],
        first_doubtful: [13.7, 9.7],
        above_some: 9.1,
        below_some: 4.2,
        tune_pieces: 975,
        test_pieces: 60,
        test_right: 63.9,
        test_unexplained: 8.6,
        no_key: 1.0,
        no_chord: 5.3,
        agreement_pieces: 150,
        both_offered: [72.9, 38.0, 48.9],
        shared: [90.7, 92.8],
        third_expert: vec![("Bach chorales", [81.0, 90.0, 97.6, 97.5, 86.2, 78.7])],
        thin: 6.6,
        thin_acceptable: 81.6,
        elsewhere_acceptable: 93.7,
        test_exact: 48.6,
        collections: vec![
            Collection { name: "WiR".into(), harmo: [61.2, 80.0], augmentednet: Some([56.4, 81.8]) },
            Collection { name: "MPS".into(), harmo: [65.6, 85.0], augmentednet: None },
        ],
        six: Collection { name: "Six".into(), harmo: [51.6, 77.3], augmentednet: Some([46.4, 82.9]) },
        closure: [vec![closure_row()], vec![closure_row()]],
        preferred: [[5.5, 4.0, 91.6, 85.0, 36.0, 83.0], [1.6, 0.53, 84.6, 74.9, 12.0, 47.0]],
    }
}

fn closure_row() -> CollectionClosure {
    let tally = |labels, found, offered, unmatched| Tally { labels, found, offered, unmatched };
    CollectionClosure {
        name: "Mozart piano sonatas".into(),
        pieces: 20,
        cadences: [tally(10.0, 8.0, 20.0, 5.0), Tally::default(), Tally::default(), Tally::default()],
        phrases: tally(0.0, 0.0, 0.0, 0.0),
        key_changes: tally(4.0, 3.0, 8.0, 2.0),
        key_changes_by_chance: 1.0,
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
fn sets_each_collection_beside_augmentednet() {
    let text = document(&figures());
    assert!(text.contains("| WiR | 61.2% | 56.4% | 80.0% | 81.8% |"));
    assert!(text.contains("| MPS | 65.6% | – | 85.0% | – |"));
}

#[test]
fn states_the_six_collections_figures_and_the_published_labels_figure() {
    let text = document(&figures());
    assert!(text.contains(
        "for 51.6% of the music, against AugmentedNet's 46.4%. On all 60 test pieces it is 48.6%."
    ));
    assert!(text.contains(
        "harmo's figure is 50.1% (from a fixed run on 1 January 2027), still ahead of AugmentedNet."
    ));
    assert!(text.contains("AugmentedNet is ahead, 82.9% to 77.3%"));
}

#[test]
fn has_only_the_sections_of_the_page() {
    let text = document(&figures());
    let headings: Vec<&str> = text.lines().filter(|l| l.starts_with('#')).collect();
    assert_eq!(
        headings,
        [
            "# Results",
            "## How good the readings are",
            "## The readings it prefers",
            "## Where it is weak",
            "## Beside a third expert",
            "## Cadences, phrase endings and key changes",
            "## Compared with other systems",
            "## How these figures are made"
        ]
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
fn refuses_to_call_some_readings_doubtful_when_few_are_unexplained() {
    assert!(fails(|f| f.rows[1][4] = 5.0));
}

#[test]
fn refuses_to_say_it_does_as_well_at_both_points_when_it_loses_good_readings() {
    assert!(fails(|f| f.end_acceptable = 86.4));
}

#[test]
fn refuses_to_say_it_offers_both_views_for_about_half_the_music_when_it_offers_them_for_more() {
    assert!(fails(|f| f.both_offered[2] = 65.0));
}

#[test]
fn refuses_to_put_augmentednet_ahead_on_the_key_when_it_is_not() {
    assert!(fails(|f| f.six.harmo[1] = 83.0));
}

#[test]
fn refuses_to_say_labels_are_corrected_when_the_figure_does_not_rise() {
    assert!(fails(|f| f.six.harmo[0] = 45.0));
}

#[test]
fn refuses_to_put_harmo_ahead_when_it_leads_by_no_more_than_the_corrections() {
    assert!(fails(|f| f.six.augmentednet = Some([48.0, 82.9])));
}

#[test]
fn refuses_the_run_on_the_published_labels_when_the_engine_has_moved_on() {
    assert!(fails(|f| f.six.harmo[0] = 55.5));
}

#[test]
fn says_where_doubtful_readings_stand_among_the_acceptable_ones() {
    let text = document(&figures());
    assert!(text.contains(
        "7.7% are ranked above every acceptable reading at their moment, 0.4% level with the first"
    ));
    assert!(text.contains("78.6% below it, and 13.4% are at moments where nothing acceptable is offered"));
    assert!(text.contains("holds only doubtful readings: 13.7% where an acceptable reading"));
    assert!(text.contains("9.1% of the doubtful readings are ranked above at least one acceptable reading"));
    assert!(text.contains("4.2% of the acceptable readings are ranked below at least one doubtful reading"));
}

#[test]
fn sets_the_shared_label_beside_a_third_expert() {
    let text = document(&figures());
    assert!(text.contains("| Bach chorales | 81.0% | 90.0% | 97.6% | 97.5% | 86.2% | 78.7% |"));
}

#[test]
fn gives_the_cadence_tables_by_collection() {
    let text = document(&figures());
    assert!(text.contains("| Mozart piano sonatas | 80% (10) | – | – | – | – | 75% (4) |"));
    assert!(text.contains("| Mozart piano sonatas | 25% (20) | – | – | – | – | 25% (8) |"));
}

#[test]
fn compares_the_readings_preferred_with_all_those_offered() {
    let text = document(&figures());
    assert!(text.contains("| The readings preferred | 1.6 | 0.53 | 84.6% | 74.9% | 12.0% | 47.0% |"));
    assert!(text.contains("33% of the preferred readings are doubtful, against 73% of all those offered"));
    assert!(text.contains("for 7.0% of the music an acceptable reading is offered only as a possible one"));
}
