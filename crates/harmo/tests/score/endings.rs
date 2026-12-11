use harmo::score::musicxml::parse_musicxml;

const NOTE: &str = "<note><pitch><step>C</step><octave>4</octave></pitch><duration>4</duration></note>";

/// Returns the (first start, start) of the later endings of a part with the given ending numbers by bar.
fn later_endings(numbers: &[Option<&str>]) -> Vec<(f64, f64)> {
    let bar = |(index, number): (usize, &Option<&str>)| {
        let ending = number.map_or(String::new(), |n| {
            format!(r#"<barline location="left"><ending number="{n}" type="start"/></barline>"#)
        });
        let attributes = if index == 0 { "<attributes><divisions>1</divisions></attributes>" } else { "" };
        format!(r#"<measure number="{index}">{ending}{attributes}{NOTE}</measure>"#)
    };
    let bars: String = numbers.iter().enumerate().map(bar).collect();
    let text = format!(r#"<score-partwise><part id="P1">{bars}</part></score-partwise>"#);
    parse_musicxml(&text).unwrap().later_endings.iter().map(|e| (e.first_start, e.start)).collect()
}

#[test]
fn a_second_ending_follows_the_music_before_the_first() {
    assert_eq!(later_endings(&[None, Some("1"), Some("2")]), vec![(4.0, 8.0)]);
}

#[test]
fn a_third_ending_follows_the_music_before_the_first() {
    assert_eq!(later_endings(&[Some("1"), Some("2"), Some("3")]), vec![(0.0, 4.0), (0.0, 8.0)]);
}

#[test]
fn an_ending_for_the_first_two_passes_is_a_first_ending() {
    assert_eq!(later_endings(&[Some("1, 2"), Some("3")]), vec![(0.0, 4.0)]);
}

#[test]
fn a_second_ending_without_a_first_is_ignored() {
    assert_eq!(later_endings(&[None, Some("2")]), vec![]);
}
