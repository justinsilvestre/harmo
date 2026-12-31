use harmo::score::model::{KeySignature, Offset};
use harmo::score::musicxml::*;

const FERMATA_SCORE: &str = r#"<score-partwise><part id="P1"><measure number="1">
    <attributes><divisions>1</divisions></attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>2</duration></note>
    <note><pitch><step>D</step><octave>4</octave></pitch><duration>2</duration>
        <notations><fermata/></notations></note>
    </measure></part></score-partwise>"#;

fn measure_starts(measures_xml: &str) -> Vec<Offset> {
    let text = format!(
        r#"<score-partwise><part id="P1"><measure number="1">
        <attributes><divisions>1</divisions><time><beats>4</beats><beat-type>4</beat-type></time></attributes>
        <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>
        </measure>{measures_xml}</part></score-partwise>"#
    );
    parse_musicxml(&text).unwrap().measures.iter().map(|m| m.start).collect()
}

#[test]
fn empty_measure_takes_no_time() {
    let next = r#"<measure number="2"><note><rest/><duration>4</duration></note></measure>"#;
    assert_eq!(measure_starts(&format!(r#"<measure number="0"/>{next}"#)), vec![0.0, 4.0, 4.0]);
}

#[test]
fn doubled_whole_bar_rest_lasts_one_bar() {
    let rests = r#"<measure number="2"><note><rest/><duration>4</duration></note>
        <note><rest/><duration>4</duration></note></measure><measure number="3"/>"#;
    assert_eq!(measure_starts(rests), vec![0.0, 4.0, 8.0]);
}

fn key_signatures(measures_xml: &str) -> Vec<KeySignature> {
    let text = format!(r#"<score-partwise><part id="P1">{measures_xml}</part></score-partwise>"#);
    parse_musicxml(&text).unwrap().key_signatures
}

const KEY_CHANGE: &str = r#"<measure number="1">
    <attributes><divisions>1</divisions><key><fifths>-3</fifths><mode>minor</mode></key></attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note></measure>
    <measure number="2"><attributes><key><fifths>0</fifths></key></attributes>
    <note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note></measure>"#;

#[test]
fn key_signature_reads_fifths() {
    let first = KeySignature { start: 0.0, fifths: -3 };
    assert_eq!(key_signatures(KEY_CHANGE)[0], first);
}

#[test]
fn key_signature_change_starts_at_its_measure() {
    assert_eq!(key_signatures(KEY_CHANGE)[1].start, 4.0);
}

#[test]
fn key_signature_of_a_transposing_part_is_read_at_sounding_pitch() {
    let clarinet = r#"<measure number="1"><attributes><divisions>1</divisions><key><fifths>2</fifths></key>
        <transpose><diatonic>-1</diatonic><chromatic>-2</chromatic></transpose></attributes></measure>"#;
    assert_eq!(key_signatures(clarinet)[0].fifths, 0);
}

#[test]
fn fermata_ends_are_read_from_notations() {
    assert_eq!(parse_musicxml(FERMATA_SCORE).unwrap().fermata_ends, vec![4.0]);
}

/// The pitches sounding at the start of a piano part whose lower staff holds the notes given, under an A4 in the upper.
fn over_lower_staff(notes_xml: &str) -> Vec<i32> {
    let text = format!(
        r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><pitch><step>A</step><octave>4</octave></pitch><duration>4</duration><voice>1</voice><staff>1</staff></note>
        <backup><duration>4</duration></backup>{notes_xml}</measure></part></score-partwise>"#
    );
    let mut sounding: Vec<i32> =
        parse_musicxml(&text).unwrap().notes.iter().filter(|n| n.onset == 0.0).map(|n| n.midi).collect();
    sounding.sort();
    sounding
}

fn low_note(step: &str, octave: i32, length: &str) -> String {
    format!(
        "<note>{length}<pitch><step>{step}</step><octave>{octave}</octave></pitch><voice>5</voice><staff>2</staff></note>"
    )
}

const GRACE: &str = "<grace/>";
const WHOLE: &str = "<duration>4</duration>";

#[test]
fn a_grace_note_below_the_chord_it_leaps_to_is_its_bass() {
    // As in Schumann's op. 16 no. 5, m. 52: a low G before B flat and D.
    let notes = low_note("G", 2, GRACE) + &low_note("B", 3, WHOLE);
    assert_eq!(over_lower_staff(&notes), vec![43, 59, 69]);
}

#[test]
fn a_slide_from_below_gives_no_bass() {
    let notes = low_note("G", 3, GRACE) + &low_note("A", 3, GRACE) + &low_note("B", 3, WHOLE);
    assert_eq!(over_lower_staff(&notes), vec![59, 69]);
}

#[test]
fn a_turn_around_a_note_gives_no_bass() {
    let notes = low_note("C", 3, GRACE) + &low_note("E", 3, GRACE) + &low_note("D", 3, WHOLE);
    assert_eq!(over_lower_staff(&notes), vec![50, 69]);
}

#[test]
fn a_grace_note_above_the_bass_is_left_out() {
    let notes = low_note("E", 3, GRACE) + &low_note("C", 3, WHOLE);
    assert_eq!(over_lower_staff(&notes), vec![48, 69]);
}

/// As in Schubert's "Die Wetterfahne", m. 8, where the piano plays the melody in octaves.
#[test]
fn a_grace_note_before_a_line_in_octaves_gives_no_bass() {
    let notes = low_note("F", 2, GRACE) + &low_note("A", 2, WHOLE);
    assert_eq!(over_lower_staff(&notes), vec![45, 69]);
}

#[test]
fn a_low_grace_note_of_the_upper_staff_is_left_out() {
    let text = r#"<score-partwise><part id="P1"><measure number="1"><attributes><divisions>1</divisions></attributes>
        <note><grace/><pitch><step>E</step><octave>4</octave></pitch><voice>1</voice><staff>1</staff></note>
        <note><pitch><step>B</step><octave>4</octave></pitch><duration>2</duration><voice>1</voice><staff>1</staff></note>
        <backup><duration>2</duration></backup>
        <note><rest/><duration>1</duration><voice>5</voice><staff>2</staff></note>
        <note><pitch><step>G</step><octave>3</octave></pitch><duration>1</duration><voice>5</voice><staff>2</staff></note>
        </measure></part></score-partwise>"#;
    assert_eq!(parse_musicxml(text).unwrap().notes.len(), 2);
}
