use harmo::score::model::*;

fn note(onset: Offset, duration: Offset) -> Note {
    Note {
        onset,
        duration,
        tpc: 0,
        midi: 60,
        part: 0,
        voice: 1,
        tied_from_previous: false,
        has_fermata: false,
    }
}

fn bar(number: &str, start: Offset) -> Measure {
    Measure { number: number.into(), start, duration: 4.0, beats: 4, beat_type: 4 }
}

/// Two bars of four quarter notes: a note that fills the first and reaches into the second, and one in the second.
fn two_bars() -> Score {
    Score {
        notes: vec![note(0.0, 6.0), note(4.0, 4.0)],
        measures: vec![bar("1", 0.0), bar("2", 4.0)],
        ..Score::default()
    }
}

#[test]
fn the_first_bars_keep_the_notes_begun_in_them() {
    assert_eq!(two_bars().first_bars(1).notes.len(), 1);
}

#[test]
fn a_note_held_past_the_last_bar_kept_ends_with_it() {
    assert_eq!(two_bars().first_bars(1).notes[0].duration, 4.0);
}

#[test]
fn the_first_bars_end_where_the_next_bar_began() {
    assert_eq!(two_bars().first_bars(1).end(), 4.0);
}

#[test]
fn asking_for_more_bars_than_there_are_keeps_the_whole_score() {
    assert_eq!(two_bars().first_bars(5).notes.len(), 2);
}
