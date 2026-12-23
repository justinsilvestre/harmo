use harmo::engine::bass::Bass;
use harmo::engine::model::KeySegment;
use harmo::engine::model::{ChordSegment, Function};
use harmo::pitch::{Tpc, tpc_from_name};
use harmo::readers::Finding;
use harmo::readers::cadence::detector::{Moment, detect};
use harmo::readers::cadence::judgment::Role;
use harmo::readers::cadence::trace::*;
use harmo::score::slicing::Slice;
use harmo::score::slicing::SliceNote;
use harmo::theory::chord::{Chord, Quality};
use harmo::theory::key::{Key, Mode};

fn tpc(name: &str) -> Tpc {
    tpc_from_name(name).unwrap()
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
    KeySegment { heard, function: Function::diatonic(Key::new(tpc("C"), Mode::Major)) }
}

/// One slice per level, in successive measures, whose highest note is `soprano` over a lower note.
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
        measure: index,
        metric_level: *level,
        phrase: 0,
        key_signature: None,
        replaces_ending: None,
        crossed: vec![],
    };
    levels.iter().enumerate().map(slice).collect()
}

/// The rules and findings of the trace of the cadence arriving on the last segment.
fn traced(segments: &[KeySegment], levels: &[u8], soprano: &str) -> Vec<Finding> {
    let slices = slices(levels, soprano);
    let judgment = detect(&Moment {
        segments,
        index: segments.len() - 1,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    trace(&judgment, &slices)
}

fn ii6_v7_i() -> [KeySegment; 3] {
    [
        segment(0, "D", Quality::Minor, "F"),
        segment(1, "G", Quality::DominantSeventh, "G"),
        segment(2, "C", Quality::Major, "C"),
    ]
}

fn rules(findings: &[Finding]) -> Vec<&'static str> {
    findings.iter().map(|f| f.rule).collect()
}

#[test]
fn an_authentic_cadence_is_traced_by_the_rules_that_decided_it_in_order() {
    assert_eq!(
        rules(&traced(&ii6_v7_i(), &[2, 2, 4], "C")),
        vec![
            "cadence.cadential_dominant",
            "cadence.prolonged_tonic",
            "cadence.approach_in_key",
            "cadence.authentic_arrival",
            "cadence.melodic_closure",
            "cadence.arrival_meter"
        ]
    );
}

#[test]
fn the_dominant_is_described_by_chord_position_and_numeral() {
    assert_eq!(traced(&ii6_v7_i(), &[2, 2, 4], "C")[0].found, "GMm7 in root position (V7 in C)");
}

#[test]
fn melodic_closure_names_the_soprano_of_an_imperfect_cadence() {
    assert_eq!(traced(&ii6_v7_i(), &[2, 2, 4], "E")[4].found, "soprano E, not the tonic: imperfect");
}

#[test]
fn a_weak_arrival_on_a_stronger_beat_says_so() {
    assert_eq!(
        traced(&ii6_v7_i(), &[2, 1, 2], "C")[5].found,
        "the arrival begins on a stronger beat than the dominant"
    );
}

#[test]
fn an_arrival_as_strong_as_the_dominant_says_so() {
    assert_eq!(
        traced(&ii6_v7_i(), &[2, 2, 2], "C")[5].found,
        "the arrival begins on a beat as strong as the dominant's"
    );
}

#[test]
fn the_approach_names_the_chord_before_the_dominant() {
    assert_eq!(
        traced(&ii6_v7_i(), &[2, 2, 4], "C")[2].found,
        "the dominant approached from Dm over F (ii6 in C), in C"
    );
}

#[test]
fn a_suspended_arrival_is_traced_with_its_resolution() {
    let segments = [
        segment(0, "D", Quality::Minor, "F"),
        segment(1, "G", Quality::DominantSeventh, "G"),
        segment(2, "D", Quality::MinorSeventh, "C"),
        segment(3, "C", Quality::Major, "C"),
    ];
    let slices = slices(&[2, 2, 4, 2], "C");
    let judgment = detect(&Moment {
        segments: &segments,
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    assert_eq!(trace(&judgment, &slices)[3].rule, "cadence.suspended_arrival");
}

#[test]
fn a_deceptive_cadence_is_traced_by_the_deceptive_arrival() {
    let mut segments = ii6_v7_i();
    segments[2] = segment(2, "A", Quality::Minor, "A");
    assert_eq!(rules(&traced(&segments, &[2, 2, 4], "C"))[3], "cadence.deceptive_arrival");
}

#[test]
fn a_half_cadence_after_a_six_four_is_timed_from_the_six_four() {
    let segments = [
        segment(0, "D", Quality::Minor, "F"),
        segment(1, "C", Quality::Major, "G"),
        segment(2, "G", Quality::Major, "G"),
    ];
    assert_eq!(traced(&segments, &[2, 4, 1], "D")[1].found, "the six-four begins on a strong beat");
}

#[test]
fn the_judgment_reads_the_six_four_of_a_half_cadence() {
    let segments = [
        segment(0, "D", Quality::Minor, "F"),
        segment(1, "C", Quality::Major, "G"),
        segment(2, "G", Quality::Major, "G"),
    ];
    let slices = slices(&[2, 4, 1], "D");
    let judgment = detect(&Moment {
        segments: &segments,
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    let roles: Vec<Role> = judgment.chords.iter().map(|c| c.role).collect();
    assert_eq!(roles, vec![Role::Preceding, Role::CadentialSixFour, Role::Arrival]);
}

#[test]
fn the_first_cadence_counts_bars_from_the_start() {
    let slices = slices(&[2, 2, 4], "C");
    let judgment = detect(&Moment {
        segments: &ii6_v7_i(),
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    let findings = trace_cadences(&[judgment], &slices);
    assert_eq!(findings[0].last().unwrap().found, "the first cadence, 2 bars into the piece");
}

#[test]
fn a_later_cadence_counts_bars_from_the_cadence_before() {
    let slices = slices(&[2, 2, 4, 2, 2, 4], "C");
    let later = [
        segment(3, "D", Quality::Minor, "F"),
        segment(4, "G", Quality::DominantSeventh, "G"),
        segment(5, "C", Quality::Major, "C"),
    ];
    let first = detect(&Moment {
        segments: &ii6_v7_i(),
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    let second = detect(&Moment {
        segments: &later,
        index: 2,
        slices: &slices,
        heard_until: f64::INFINITY,
        endings: &[],
    })
    .unwrap();
    let findings = trace_cadences(&[first, second], &slices);
    assert_eq!(findings[1].last().unwrap().found, "3 bars after the cadence before");
}
