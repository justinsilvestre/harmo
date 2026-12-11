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
