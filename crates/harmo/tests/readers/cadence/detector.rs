mod lone;
mod restatement;
mod standing;

use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::Finding;
use harmo::readers::cadence::CadenceKind;
use harmo::readers::cadence::detector::*;
use harmo::readers::cadence::judgment::Judgment;
use harmo::readers::cadence::rules::HALF_ARRIVAL;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::Key;
use harmo::theory::key::Mode;

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
}

fn c_major() -> Key {
    Key::new(tpc("C"), Mode::Major)
}

/// A segment of C major that opens on slice `start` with the chord on `root` over `bass`.
fn segment(start: u32, root: &str, quality: Quality, bass: &str) -> KeySegment {
    let bass = Bass { note: Some((36, tpc(bass))), ..Bass::default() };
    let heard = ChordSegment {
        chord: Chord::new(tpc(root), quality),
        start,
        duration: 1.0,
        members_heard: 0,
        bass,
        held_bass: None,
        listening: Default::default(),
    };
    KeySegment { heard, function: Function::diatonic(c_major()) }
}

/// One slice per segment, at the given metric levels, whose highest note is `soprano` over a lower note.
fn slices(levels: &[u8], soprano: &str) -> Vec<Slice> {
    let note = |name: &str, midi: i32, level: u8| SliceNote {
        tpc: tpc(name),
        midi,
        attacked: true,
        part: 0,
        voice: 1,
        melody: false,
        onset_level: level,
    };
    let slice = |(index, level): (usize, &u8)| Slice {
        start: index as f64,
        duration: 1.0,
        notes: vec![note("C", 48, *level), note(soprano, 72, *level)],
        measure: 0,
        metric_level: *level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    levels.iter().enumerate().map(slice).collect()
}

fn detect_at(segments: &[KeySegment], index: usize, levels: &[u8], soprano: &str) -> Option<CadenceKind> {
    let slices = slices(levels, soprano);
    detect(&Moment { segments, index, slices: &slices, heard_until: f64::INFINITY, endings: &[] })
        .map(|judgment| judgment.kind)
}

fn ii6() -> KeySegment {
    segment(0, "D", Quality::Minor, "F")
}

#[test]
fn dominant_seventh_to_tonic_with_the_tonic_on_top_is_perfect() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "C"), Some(CadenceKind::Pac));
}

#[test]
fn the_third_on_top_makes_the_cadence_imperfect() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "E"), Some(CadenceKind::Iac));
}

#[test]
fn the_submediant_in_place_of_the_tonic_is_deceptive() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "A", Quality::Minor, "A")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "C"), Some(CadenceKind::Deceptive));
}

#[test]
fn a_dominant_between_root_position_tonics_prolongs_the_tonic() {
    let segments = [
        segment(0, "C", Quality::Major, "C"),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "C", Quality::Major, "C"),
    ];
    assert_eq!(detect_at(&segments, 2, &[4, 2, 4], "C"), None);
}

#[test]
fn an_inverted_dominant_makes_no_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "B"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "C"), None);
}

#[test]
fn a_tonic_on_a_weaker_beat_than_its_dominant_makes_no_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 1], "C"), None);
}

#[test]
fn a_dominant_triad_that_has_not_resolved_is_a_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G")];
    assert_eq!(detect_at(&segments, 1, &[2, 4], "D"), Some(CadenceKind::Half));
}

/// The slices of `slices`, with the dominant's slice (the second) sounding only the given notes.
fn with_dominant_sounding(levels: &[u8], notes: &[(&str, i32)]) -> Vec<Slice> {
    let mut found = slices(levels, "D");
    found[1].notes = notes
        .iter()
        .map(|&(name, midi)| SliceNote {
            tpc: tpc(name),
            midi,
            attacked: true,
            part: 0,
            voice: 1,
            melody: false,
            onset_level: levels[1],
        })
        .collect();
    found
}

#[test]
fn a_dominant_heard_as_a_single_voice_is_no_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G")];
    let slices = with_dominant_sounding(&[2, 4], &[("G", 67)]);
    let finding = judge(&Moment {
        segments: &segments,
        index: 1,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap_err();
    assert_eq!(finding.rule, HALF_ARRIVAL.id);
}

#[test]
fn a_dominant_doubled_in_octaves_may_be_a_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G")];
    let slices = with_dominant_sounding(&[2, 4], &[("G", 55), ("G", 67)]);
    let kind = detect(&Moment {
        segments: &segments,
        index: 1,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .map(|j| j.kind);
    assert_eq!(kind, Some(CadenceKind::Half));
}

#[test]
fn a_dominant_that_resolves_within_the_lag_is_no_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 4], "E"), None);
}

#[test]
fn a_dominant_stands_where_the_notes_do_not_state_the_tonic_after_it() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 4], "D"), Some(CadenceKind::Half));
}

#[test]
fn a_seventh_added_after_the_dominant_arrives_leaves_the_half_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "G", Quality::DominantSeventh, "G")];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 2], "D"), Some(CadenceKind::Half));
}

#[test]
fn a_seventh_added_before_the_tonic_does_not_keep_the_half_cadence() {
    let segments = [
        ii6(),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "G", Quality::DominantSeventh, "G"),
        segment(3, "C", Quality::Major, "C"),
    ];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 2, 4], "E"), None);
}

#[test]
fn a_dominant_that_goes_elsewhere_before_the_tonic_is_a_half_cadence() {
    let segments = [
        ii6(),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "F", Quality::Major, "A"),
        segment(3, "C", Quality::Major, "C"),
    ];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 2, 4], "E"), Some(CadenceKind::Half));
}

#[test]
fn a_dominant_under_a_fermata_before_its_tonic_is_a_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    let mut slices = slices(&[2, 4, 4], "E");
    slices[2].phrase = 1;
    let judgment = detect(&Moment {
        segments: &segments,
        index: 1,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    });
    assert_eq!(judgment.map(|judgment| judgment.kind), Some(CadenceKind::Half));
}

#[test]
fn a_dominant_whose_tonic_arrives_on_a_weaker_beat_is_a_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 2], "D"), Some(CadenceKind::Half));
}

#[test]
fn a_neighboring_dominant_between_tonics_is_no_half_cadence() {
    let tonic = |start| segment(start, "C", Quality::Major, "C");
    let segments = [tonic(0), segment(1, "G", Quality::Major, "G"), tonic(2)];
    assert_eq!(detect_at(&segments, 1, &[2, 4, 2], "E"), None);
}

#[test]
fn a_dominant_already_sounding_before_is_no_half_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "F"), segment(2, "G", Quality::Major, "G")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "D"), None);
}

#[test]
fn a_melodic_appoggiatura_over_the_tonic_is_judged_by_its_resolution() {
    let segments = [
        ii6(),
        segment(1, "G", Quality::DominantSeventh, "G"),
        KeySegment {
            heard: ChordSegment { duration: 2.0, ..segment(2, "C", Quality::Major, "C").heard },
            ..segment(2, "C", Quality::Major, "C")
        },
    ];
    let mut levels = slices(&[2, 2, 4, 2], "D");
    levels[3].notes[1].tpc = tpc("C");
    let judgment = detect(&Moment {
        segments: &segments,
        index: 2,
        slices: &levels,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    assert_eq!(judgment.kind, CadenceKind::Pac);
}

#[test]
fn a_dominant_seventh_is_no_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::DominantSeventh, "G")];
    assert_eq!(detect_at(&segments, 1, &[2, 4], "D"), None);
}

#[test]
fn a_half_cadence_after_a_cadential_six_four_is_timed_from_the_six_four() {
    let segments = [ii6(), segment(1, "C", Quality::Major, "G"), segment(2, "G", Quality::Major, "G")];
    assert_eq!(detect_at(&segments, 2, &[2, 4, 1], "D"), Some(CadenceKind::Half));
}

#[test]
fn a_tonic_on_a_beat_as_strong_as_its_dominant_makes_a_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 2], "C"), Some(CadenceKind::Pac));
}

/// ii6, a dominant whose segment opens on beat 1 of 6/8 with its six-four, or with `opening`, and resolves an
/// eighth before beat 2, and the tonic on beat 2 (Mozart, K. 331/i, m. 8).
fn feminine_cadence(opening: &[(&str, i32)]) -> Option<CadenceKind> {
    let dominant = segment(1, "G", Quality::DominantSeventh, "G");
    let dominant = KeySegment { heard: ChordSegment { duration: 2.0, ..dominant.heard }, ..dominant };
    let segments = [ii6(), dominant, segment(3, "C", Quality::Major, "C")];
    let mut slices = slices(&[1, 4, 1, 2], "C");
    let sounding = |notes: &[(&str, i32)]| with_dominant_sounding(&[1, 4], notes)[1].notes.clone();
    slices[1].notes = sounding(opening);
    slices[2].notes = sounding(&[("G", 43), ("B", 59), ("F", 65)]);
    detect(&Moment { segments: &segments, index: 2, slices: &slices, heard_until: 4.0, endings: &[] })
        .map(|judgment| judgment.kind)
}

#[test]
fn a_tonic_is_compared_with_its_dominant_from_where_the_six_four_resolves() {
    assert_eq!(feminine_cadence(&[("G", 43), ("C", 60), ("E", 64)]), Some(CadenceKind::Pac));
}

#[test]
fn a_tonic_on_a_weaker_beat_than_a_dominant_without_a_six_four_makes_no_cadence() {
    assert_eq!(feminine_cadence(&[("G", 43), ("B", 59), ("D", 62)]), None);
}

/// ii6, a G major triad heard over `heard` in the bass, whose bass line is `line`, a slice to a note, and the tonic.
fn cadence_after(heard: &str, line: &[(&str, i32)]) -> Option<CadenceKind> {
    let dominant = segment(1, "G", Quality::DominantSeventh, heard);
    let duration = line.len() as f64;
    let dominant = KeySegment { heard: ChordSegment { duration, ..dominant.heard }, ..dominant };
    let last = line.len() + 1;
    let segments = [ii6(), dominant, segment(last as u32, "C", Quality::Major, "C")];
    let mut slices = slices(&vec![4; last + 1], "C");
    for (slice, &note) in slices[1..].iter_mut().zip(line) {
        slice.notes = with_dominant_sounding(&[1, 4], &[note, ("D", 74)])[1].notes.clone();
    }
    detect(&Moment { segments: &segments, index: 2, slices: &slices, heard_until: 9.0, endings: &[] })
        .map(|judgment| judgment.kind)
}

#[test]
fn a_dominant_whose_bass_settles_on_the_root_makes_a_cadence() {
    assert_eq!(cadence_after("D", &[("D", 50), ("G", 43), ("G", 43)]), Some(CadenceKind::Pac));
}

#[test]
fn a_dominant_whose_bass_leaves_the_root_below_it_makes_no_cadence() {
    assert_eq!(cadence_after("G", &[("G", 55), ("B", 47)]), None);
}

#[test]
fn a_seventh_that_the_bass_passes_through_leaves_the_dominant_in_root_position() {
    assert_eq!(cadence_after("G", &[("G", 43), ("F", 41)]), Some(CadenceKind::Pac));
}

#[test]
fn a_chord_broken_over_the_root_stays_in_root_position() {
    assert_eq!(cadence_after("G", &[("G", 43), ("D", 50), ("B", 47)]), Some(CadenceKind::Pac));
}

#[test]
fn a_root_after_an_inverted_dominant_does_not_put_it_in_root_position() {
    assert_eq!(cadence_after("B", &[("B", 47), ("G", 43)]), None);
}

#[test]
fn a_melody_left_alone_does_not_change_the_position() {
    let mut slices = slices(&[2, 4, 1, 4], "C");
    slices[1].notes = with_dominant_sounding(&[1, 4], &[("B", 47), ("D", 74)])[1].notes.clone();
    slices[2].notes = with_dominant_sounding(&[1, 4], &[("G", 79)])[1].notes.clone();
    slices[2].notes[0].melody = true;
    let dominant = segment(1, "G", Quality::Major, "G");
    let dominant = KeySegment { heard: ChordSegment { duration: 2.0, ..dominant.heard }, ..dominant };
    let segments = [ii6(), dominant, segment(3, "C", Quality::Major, "C")];
    let moment = Moment { segments: &segments, index: 2, slices: &slices, heard_until: 9.0, endings: &[] };
    assert!(detect(&moment).is_none());
}

fn g_major() -> Key {
    Key::new(tpc("G"), Mode::Major)
}

/// Am, D7 heard as V7/V in C, and G heard in G major, then `next`, heard as the reading of the G chord is judged
/// (Bach, Prelude in C, WTC I, mm. 9–11).
fn arrival_in_g(next: &[KeySegment], quality: Quality) -> Option<Judgment> {
    let applied = segment(1, "D", Quality::DominantSeventh, "D");
    let function = Function { tonicized: Some(g_major()), ..applied.function };
    let arrival = segment(2, "G", quality, "G");
    let arrival = KeySegment { function: Function::diatonic(g_major()), ..arrival };
    let segments =
        [&[segment(0, "A", Quality::Minor, "A"), KeySegment { function, ..applied }, arrival], next].concat();
    let mut slices = slices(&[4; 4], "B");
    slices[1].notes = with_dominant_sounding(&[1, 4], &[("D", 38), ("F#", 66)])[1].notes.clone();
    slices[3].notes = with_dominant_sounding(&[1, 4], &[("C", 48), ("E", 76)])[1].notes.clone();
    detect(&Moment { segments: &segments, index: 2, slices: &slices, heard_until: 4.0, endings: &[] })
}

#[test]
fn an_applied_dominant_makes_a_cadence_in_the_key_where_the_music_arrives() {
    let cadence = arrival_in_g(&[], Quality::Major).map(|judgment| (judgment.kind, judgment.key));
    assert_eq!(cadence, Some((CadenceKind::Iac, g_major())));
}

#[test]
fn an_arrival_that_gains_a_seventh_makes_no_cadence_in_its_key() {
    let next = segment(3, "G", Quality::DominantSeventh, "G");
    assert!(arrival_in_g(&[next], Quality::Major).is_none());
}

#[test]
fn an_arrival_that_goes_on_to_the_old_tonic_makes_no_cadence_in_its_key() {
    let next = segment(3, "C", Quality::Major, "C");
    assert!(arrival_in_g(&[next], Quality::Major).is_none());
}

#[test]
fn an_arrival_with_a_seventh_makes_no_cadence_in_its_key() {
    assert!(arrival_in_g(&[], Quality::MajorSeventh).is_none());
}

#[test]
fn an_arrival_under_a_sounding_seventh_makes_no_cadence_in_its_key() {
    let applied = segment(1, "D", Quality::DominantSeventh, "D");
    let function = Function { tonicized: Some(g_major()), ..applied.function };
    let arrival = segment(2, "G", Quality::Major, "G");
    let arrival = KeySegment { function: Function::diatonic(g_major()), ..arrival };
    let segments = [segment(0, "A", Quality::Minor, "A"), KeySegment { function, ..applied }, arrival];
    let mut slices = slices(&[4; 3], "B");
    slices[1].notes = with_dominant_sounding(&[1, 4], &[("D", 38), ("F#", 66)])[1].notes.clone();
    slices[2].notes = with_dominant_sounding(&[1, 4], &[("G", 43), ("F", 65)])[1].notes.clone();
    assert!(
        detect(&Moment { segments: &segments, index: 2, slices: &slices, heard_until: 4.0, endings: &[] })
            .is_none()
    );
}

#[test]
fn a_dominant_reached_from_another_key_makes_no_cadence() {
    let mut before = ii6();
    before.function = Function::diatonic(Key::new(tpc("F"), Mode::Major));
    let segments =
        [before, segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert_eq!(detect_at(&segments, 2, &[2, 2, 4], "C"), None);
}

#[test]
fn a_six_four_in_the_key_does_not_hide_an_approach_from_another_key() {
    let mut before = ii6();
    before.function = Function::diatonic(Key::new(tpc("F"), Mode::Major));
    let segments = [
        before,
        segment(1, "C", Quality::Major, "G"),
        segment(2, "G", Quality::DominantSeventh, "G"),
        segment(3, "C", Quality::Major, "C"),
    ];
    assert_eq!(detect_at(&segments, 3, &[2, 4, 2, 4], "C"), None);
}

/// V7, then ii7 over the tonic bass (suspensions), resolving to I.
fn suspended() -> [KeySegment; 4] {
    [
        ii6(),
        segment(1, "G", Quality::DominantSeventh, "G"),
        segment(2, "D", Quality::MinorSeventh, "C"),
        segment(3, "C", Quality::Major, "C"),
    ]
}

#[test]
fn suspensions_over_the_tonic_bass_arrive_with_the_bass() {
    assert_eq!(detect_at(&suspended(), 2, &[2, 2, 4, 2], "C"), Some(CadenceKind::Pac));
}

#[test]
fn suspensions_that_have_not_resolved_within_the_lag_make_no_cadence() {
    assert_eq!(detect_at(&suspended()[..3], 2, &[2, 2, 4], "C"), None);
}

#[test]
fn a_suspended_arrival_is_perfect_by_the_pitch_its_suspensions_resolve_to() {
    let mut levels = slices(&[2, 2, 4, 2], "D");
    levels[3].notes[1].tpc = tpc("E");
    let judgment = detect(&Moment {
        segments: &suspended(),
        index: 2,
        slices: &levels,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    assert_eq!(judgment.kind, CadenceKind::Iac);
}

fn judge_at(segments: &[KeySegment], index: usize, levels: &[u8]) -> Result<Judgment, Finding> {
    let slices = slices(levels, "C");
    judge(&Moment { segments, index, slices: &slices, heard_until: f64::INFINITY, endings: &[] })
}

#[test]
fn a_rejected_arrival_names_the_rule_that_rejected_it() {
    let segments = [
        segment(0, "C", Quality::Major, "C"),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "C", Quality::Major, "C"),
    ];
    assert_eq!(judge_at(&segments, 2, &[4, 2, 4]).unwrap_err().rule, "cadence.prolonged_tonic");
}

#[test]
fn a_dominant_that_resolves_is_rejected_by_the_half_arrival() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    let slices = slices(&[2, 4, 4], "E");
    let moment =
        Moment { segments: &segments, index: 1, slices: &slices, heard_until: f64::INFINITY, endings: &[] };
    assert_eq!(judge(&moment).unwrap_err().rule, "cadence.half_arrival");
}

#[test]
fn a_chord_with_no_dominant_before_or_on_it_is_no_candidate() {
    let segments = [ii6(), segment(1, "F", Quality::Major, "F")];
    assert_eq!(judge_at(&segments, 1, &[2, 4]).unwrap_err().rule, "cadence.cadential_dominant");
}

#[test]
fn a_dominant_triad_on_a_strong_beat_before_its_tonic_may_be_a_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    let judgment = judge_at(&segments, 2, &[2, 4, 4]).unwrap();
    assert_eq!(judgment.alternatives[0].kind, CadenceKind::Half);
}

#[test]
fn a_seventh_added_after_the_dominant_arrives_keeps_the_half_cadence_alternative() {
    let segments = [
        ii6(),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "G", Quality::DominantSeventh, "G"),
        segment(3, "C", Quality::Major, "C"),
    ];
    let judgment = judge_at(&segments, 3, &[2, 4, 1, 4]).unwrap();
    assert_eq!(judgment.alternatives[0].arrival().heard.start, 1);
}

#[test]
fn a_dominant_seventh_from_its_onset_offers_no_half_cadence() {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    assert!(judge_at(&segments, 2, &[2, 4, 4]).unwrap().alternatives.is_empty());
}

#[test]
fn a_dominant_on_a_weak_beat_offers_no_half_cadence() {
    let segments = [ii6(), segment(1, "G", Quality::Major, "G"), segment(2, "C", Quality::Major, "C")];
    assert!(judge_at(&segments, 2, &[2, 1, 4]).unwrap().alternatives.is_empty());
}

/// Judges I–V–I in C major, the arrival on slice 2, with a fermata ending as slice `after_fermata` begins.
fn judge_before_fermata(after_fermata: usize) -> Result<Judgment, Finding> {
    let segments = [
        segment(0, "C", Quality::Major, "C"),
        segment(1, "G", Quality::Major, "G"),
        segment(2, "C", Quality::Major, "C"),
    ];
    let mut slices = slices(&[4, 2, 4, 4, 4, 4], "C");
    slices[after_fermata..].iter_mut().for_each(|slice| slice.phrase = 1);
    judge(&Moment {
        segments: &segments,
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
}

#[test]
fn a_tonic_under_a_fermata_after_i_v_ends_a_cadence() {
    assert_eq!(judge_before_fermata(3).unwrap().kind, CadenceKind::Pac);
}

#[test]
fn a_fermata_beyond_what_is_heard_of_the_arrival_leaves_the_tonic_prolonged() {
    assert_eq!(judge_before_fermata(5).unwrap_err().rule, "cadence.prolonged_tonic");
}

/// Slices for ii6–V7–I with the tonic on a weaker beat than its dominant, and a fermata ending as slice
/// `after_fermata` begins.
fn weak_tonic_slices(after_fermata: usize) -> Vec<Slice> {
    let mut slices = slices(&[2, 3, 2, 4, 4, 4], "C");
    slices[after_fermata..].iter_mut().for_each(|slice| slice.phrase = 1);
    slices
}

fn judge_weak_tonic(slices: &[Slice]) -> Result<Judgment, Finding> {
    let segments =
        [ii6(), segment(1, "G", Quality::DominantSeventh, "G"), segment(2, "C", Quality::Major, "C")];
    judge(&Moment { segments: &segments, index: 2, slices, heard_until: f64::INFINITY, endings: &[] })
}

#[test]
fn a_tonic_under_a_fermata_may_arrive_on_a_weaker_beat_than_its_dominant() {
    assert_eq!(judge_weak_tonic(&weak_tonic_slices(3)).unwrap().kind, CadenceKind::Pac);
}

#[test]
fn a_fermata_beyond_what_is_heard_leaves_a_weak_beat_tonic_rejected() {
    assert_eq!(judge_weak_tonic(&weak_tonic_slices(5)).unwrap_err().rule, "cadence.arrival_meter");
}

#[test]
fn a_weak_beat_tonic_under_a_fermata_is_traced_to_the_fermata() {
    let slices = weak_tonic_slices(3);
    let judgment = judge_weak_tonic(&slices).unwrap();
    let meter = harmo::readers::cadence::trace::trace(&judgment, &slices).pop().unwrap();
    assert!(meter.found.contains("fermata"));
}
