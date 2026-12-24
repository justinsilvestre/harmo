use harmo::engine::ruleset::{Overrides, RuleSet};
use harmo::engine::search::analyze;
use harmo::heard::Heard;
use harmo::offers::config::OfferConfig;
use harmo::readers::phrase::conditions::ends_phrase;
use harmo::rules::default_rules;
use harmo::score::slicing::{Slice, SliceNote};

/// Six C major chords a quarter note apart, each as long as `durations` gives it, with a silence where it is shorter.
fn chords(durations: [f64; 6]) -> Vec<Slice> {
    let note = |(tpc, midi): (i32, i32)| SliceNote {
        tpc,
        midi,
        attacked: true,
        part: 0,
        voice: midi as u16,
        melody: false,
        onset_level: 2,
    };
    let slice = |start: f64, duration: f64, notes: Vec<SliceNote>| Slice {
        start,
        duration,
        notes,
        measure: 0,
        metric_level: 2,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    let mut slices = Vec::new();
    for (index, duration) in durations.into_iter().enumerate() {
        let start = index as f64;
        slices.push(slice(start, duration, [(0, 48), (4, 52), (1, 55)].map(note).to_vec()));
        if duration < 1.0 {
            slices.push(slice(start + duration, 1.0 - duration, vec![]));
        }
    }
    slices
}

/// Whether a phrase ends at slice `now`, with all the music heard.
fn ends(slices: &[Slice], now: usize, has_perfect_cadence: bool) -> bool {
    let rules = RuleSet::new(default_rules(), &Overrides::new()).unwrap();
    let analysis = analyze(slices, &rules, &OfferConfig::default().engine);
    ends_phrase(&Heard::through(&analysis, slices, now, slices.len() - 1), has_perfect_cadence)
}

const WITH_A_REST_AFTER_THE_THIRD: [f64; 6] = [1.0, 1.0, 0.5, 1.0, 1.0, 1.0];

#[test]
fn a_phrase_ends_before_all_the_voices_fall_silent() {
    assert!(ends(&chords(WITH_A_REST_AFTER_THE_THIRD), 2, false));
}

#[test]
fn no_phrase_ends_where_the_music_goes_on() {
    assert!(!ends(&chords([1.0; 6]), 2, false));
}

#[test]
fn a_phrase_ends_at_a_perfect_cadence_though_the_music_goes_on() {
    assert!(ends(&chords([1.0; 6]), 2, true));
}

#[test]
fn a_perfect_cadence_after_a_silence_ends_no_phrase() {
    assert!(!ends(&chords(WITH_A_REST_AFTER_THE_THIRD), 4, true));
}

#[test]
fn a_phrase_ends_before_the_onset_after_a_fermata() {
    let mut slices = chords([1.0; 6]);
    slices[3..].iter_mut().for_each(|slice| slice.phrase = 1);
    assert!(ends(&slices, 2, false));
}

#[test]
fn a_phrase_ends_on_the_last_onset() {
    assert!(ends(&chords([1.0; 6]), 5, false));
}
